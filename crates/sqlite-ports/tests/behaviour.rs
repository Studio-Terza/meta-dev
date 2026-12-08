use std::collections::BTreeSet;
use std::fs::{self, File};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, SystemTime};
use test_failure::{Failed, Passed};

use design_messages::{DayCalls, Overran, Overruns, Reach, SessionCursors, SessionRecords, StreamSchema};
use file_ports::Disk;
use gh_ports::{CheckName, PullNumber};
use invariants::{Ignoring, ignored};
use machine::{Answered, Asked, Commit, Fetch, Request, Stores};
use port_core::{Op, Port, Run};
use proptest::option;
use proptest::prelude::{any, prop_assert, prop_assert_eq, proptest};
use proptest::test_runner::{Config, RngSeed};
use sqlite_ports::{Sqlite, SqliteOpener};
use store_ports::{
    Batch, Busy, Column, ColumnFailure, Execute, Lock, Opens, Schema, Statement, StoreFailure, Write, Written,
};
use tempfile::TempDir;
use timer_ports::Wall;
use transcript_ports::{Authorship, Body, Cursor, Instant, Offset, Read, SessionId, TaskId, Trigger, Uuid};

ignored! {
    enum Ignored {
        Unread => "a raw value that does not read back is None, which the roundtrip reports",
    }
}

#[derive(Op)]
struct Resumed;

#[derive(Op)]
struct HalfWritten;

#[derive(Statement)]
#[statement(
    r#"
INSERT INTO
  cursors (session, read_to)
VALUES
  ('s', 7)
"#
)]
struct Seventh;

#[derive(Statement)]
#[statement(
    r#"
INSERT INTO
  cursors (session, read_to)
VALUES
  ('s', 1)
"#
)]
struct First;

#[derive(Statement)]
#[statement(
    r#"
INSERT INTO
  cursors (session, read_to)
VALUES
  ('s', 2)
"#
)]
struct Second;

impl Batch for Resumed {
    type Failure = StoreFailure;

    type Done = Written;

    fn written(self, statements: &mut impl Execute) -> Result<Written, StoreFailure> {
        statements.written([Seventh.prepared()])
    }
}

impl Batch for HalfWritten {
    type Failure = StoreFailure;

    type Done = Written;

    fn written(self, statements: &mut impl Execute) -> Result<Written, StoreFailure> {
        statements.written([First.prepared(), Second.prepared()])
    }
}

struct Altered;

impl Schema for Altered {
    const SQL: &'static str = include_str!("altered.sql");
}

struct Place {
    directory: TempDir,
}

impl Place {
    fn new() -> Result<Place, std::io::Error> {
        TempDir::new().map(|directory| Place { directory })
    }

    fn store(&self) -> PathBuf {
        self.directory.path().join(".meta").join("design.sqlite")
    }

    fn shelved(folder: &Path) -> Result<Vec<PathBuf>, Failed> {
        let listed: BTreeSet<PathBuf> =
            fs::read_dir(folder)?.map(|entry| entry.map(|found| found.path())).collect::<Result<_, _>>()?;
        Ok(listed.into_iter().collect())
    }

    fn aged(files: &[PathBuf], ago: Duration) -> Result<Vec<SystemTime>, Failed> {
        let then = SystemTime::now() - ago;
        files
            .iter()
            .map(|file| Ok(File::options().write(true).open(file)?.set_modified(then).map(|()| then)?))
            .collect()
    }

    fn opened<S: Schema>(&self) -> <SqliteOpener<Disk> as Opens>::Store {
        SqliteOpener::new(Disk).file::<S>(file_ports::Location::from(self.store()))
    }

    fn cursor(store: &Port<'_, Sqlite<Disk>>) -> Result<Cursor, Failed> {
        Ok(store.ask(store_ports::Read(SessionCursors))?.resuming(&SessionId::try_new("s".to_owned())?))
    }
}

#[test]
fn a_store_opens_lazily_and_creates_its_directory_on_the_first_op() -> Result<ExitCode, Failed> {
    let place = Place::new()?;
    let run = Run::root();
    let store = run.port(place.opened::<StreamSchema>());
    assert!(place.store().metadata().is_err());
    assert_eq!(store.ask(Write(Resumed))?, Written::new(1));
    assert!(place.store().metadata().is_err());
    let [stamped] = <[PathBuf; 1]>::try_from(Place::shelved(&place.store().with_extension(""))?)
        .map_err(|found| format!("{found:?}"))?;
    let names: Vec<_> =
        Place::shelved(&stamped)?.into_iter().filter_map(|file| file.file_name().map(ToOwned::to_owned)).collect();
    Passed::equal(
        names.as_slice(),
        &["design.sqlite", "design.sqlite-shm", "design.sqlite-wal"].map(std::ffi::OsString::from),
    )
}

#[test]
fn reopening_a_store_under_its_own_schema_keeps_its_rows() -> Result<ExitCode, Failed> {
    let place = Place::new()?;
    let run = Run::root();
    assert_eq!(run.port(place.opened::<StreamSchema>()).ask(Write(Resumed))?, Written::new(1));
    let reopened = run.port(place.opened::<StreamSchema>());
    Passed::equal(&Place::cursor(&reopened)?, &Cursor::new(Offset::try_new(7)?))
}

#[test]
fn a_store_for_another_schema_has_its_own_file_and_neither_empties_the_other() -> Result<ExitCode, Failed> {
    let place = Place::new()?;
    let run = Run::root();
    assert_eq!(run.port(place.opened::<StreamSchema>()).ask(Write(Resumed))?, Written::new(1));
    let altered = run.port(place.opened::<Altered>());
    assert_eq!(Place::cursor(&altered)?, Cursor::default());
    assert_eq!(altered.ask(Write(Resumed))?, Written::new(1));
    let restored = run.port(place.opened::<StreamSchema>());
    assert_eq!(Place::cursor(&restored)?, Cursor::new(Offset::try_new(7)?));
    Passed::equal(&Place::shelved(&place.store().with_extension(""))?.len(), &2)
}

#[test]
fn opening_a_store_deletes_other_schemas_stores_and_the_unstamped_one_once_unused_for_a_day() -> Result<ExitCode, Failed>
{
    let place = Place::new()?;
    let run = Run::root();
    assert_eq!(run.port(place.opened::<Altered>()).ask(Write(Resumed))?, Written::new(1));
    let [altered] = <[PathBuf; 1]>::try_from(Place::shelved(&place.store().with_extension(""))?)
        .map_err(|found| format!("{found:?}"))?;
    let unstamped = [place.store(), place.store().with_extension("sqlite-wal")];
    unstamped.iter().try_for_each(|file| fs::write(file, []))?;
    let lately = Duration::from_hours(1);
    Place::aged(&Place::shelved(&altered)?, lately)?;
    Place::aged(&unstamped, lately)?;
    assert_eq!(run.port(place.opened::<StreamSchema>()).ask(Write(Resumed))?, Written::new(1));
    assert!(altered.metadata().is_ok() && unstamped.iter().all(|file| file.metadata().is_ok()));
    let unused = Duration::from_hours(48);
    Place::aged(&Place::shelved(&altered)?, unused)?;
    Place::aged(&unstamped, unused)?;
    let reopened = run.port(place.opened::<StreamSchema>());
    assert_eq!(Place::cursor(&reopened)?, Cursor::new(Offset::try_new(7)?));
    assert!(altered.metadata().is_err() && unstamped.iter().all(|file| file.metadata().is_err()));
    Passed::equal(&Place::shelved(&place.store().with_extension(""))?.len(), &1)
}

#[test]
fn a_failing_statement_rolls_back_the_whole_batch() -> Result<ExitCode, Failed> {
    let run = Run::root();
    let store = run.port(SqliteOpener::new(Disk).in_memory::<StreamSchema>());
    assert!(store.ask(Write(HalfWritten)).is_err());
    Passed::equal(&Place::cursor(&store)?, &Cursor::default())
}

#[test]
fn a_held_lock_refuses_other_file_handles_until_it_ends_and_a_second_memory_lock_until_dropped()
-> Result<ExitCode, Failed> {
    let place = Place::new()?;
    let run = Run::root();
    let (first, second, memory) = (
        run.port(place.opened::<StreamSchema>()),
        run.port(place.opened::<StreamSchema>()),
        run.port(SqliteOpener::new(Disk).in_memory::<StreamSchema>()),
    );
    let (held, claimed) = (first.acquire(Lock)?, memory.acquire(Lock)?);
    assert!(matches!((second.acquire(Lock), memory.acquire(Lock)), (Err(Busy::Taken(_)), Err(Busy::Claimed))));
    let _released = held.end()?;
    drop(claimed);
    Passed::equal(&(second.acquire(Lock).is_ok(), memory.acquire(Lock).is_ok()), &(true, true))
}

struct Stored;

impl Stored {
    fn back<Value: Column<Raw: Clone>>(raw: &Value::Raw) -> Option<Value> {
        Value::from_raw(raw.clone()).ignoring(Ignored::Unread)
    }
}

proptest! {
    #![proptest_config(Config { failure_persistence: None, rng_seed: RngSeed::Fixed(0), ..Config::default() })]
    #[test]
    fn every_column_reads_back_and_refuses_what_it_cannot_hold(uuid in any::<Uuid>(), session in any::<SessionId>(), instant in any::<Instant>(), body in any::<Body>(), offset in any::<Offset>(), optional in option::of(any::<Body>()), task in any::<TaskId>(), misspelled in "[a-z]{0,3}[A-Z ]{1,3}", negative in i64::MIN..0) {
        prop_assert_eq!(Stored::back::<Uuid>(&uuid.raw()), Some(uuid));
        prop_assert_eq!(Stored::back::<SessionId>(&session.raw()), Some(session));
        prop_assert_eq!(Stored::back::<Instant>(&instant.raw()), Some(instant));
        prop_assert_eq!(Stored::back::<Body>(&body.raw()), Some(body));
        prop_assert_eq!(Stored::back::<Offset>(&offset.raw()), Some(offset));
        prop_assert_eq!(Stored::back::<Option<Body>>(&optional.raw()), Some(optional));
        prop_assert_eq!(Stored::back::<TaskId>(&task.raw()), Some(task));
        prop_assert!(matches!(Authorship::from_raw(misspelled), Err(ColumnFailure::Misspelled(_))));
        prop_assert!(matches!(Offset::from_raw(negative), Err(ColumnFailure::Refused(_))));
    }
}

#[test]
fn every_named_column_reads_back_as_its_variant() -> Result<ExitCode, Failed> {
    Passed::all(
        [Authorship::Owner, Authorship::Lead]
            .map(|author| Passed::equal(&Stored::back::<Authorship>(&author.raw()), &Some(author))),
    )
}

#[test]
fn a_pull_number_and_a_check_name_read_back_and_refuse_zero_blank_and_control_characters() -> Result<ExitCode, Failed> {
    let pull = NonZeroU32::new(u32::MAX).map(PullNumber::new);
    let check = CheckName::try_new("CI / test (macos)".to_owned())?;
    assert_eq!(pull.and_then(|number| Stored::back::<PullNumber>(&number.raw())), pull);
    assert_eq!(Stored::back::<CheckName>(&check.raw()), Some(check));
    assert!(matches!(PullNumber::from_raw(0), Err(ColumnFailure::Unfit(_))));
    assert!(matches!(PullNumber::from_raw(i64::from(u32::MAX) + 1), Err(ColumnFailure::Unfit(_))));
    Passed::all(["", "ci\ntest", "\u{7f}"].map(|refused| {
        Passed::equal(&matches!(CheckName::from_raw(refused.to_owned()), Err(ColumnFailure::Refused(_))), &true)
    }))
}

#[test]
fn forked_transcripts_sharing_an_opening_each_keep_it_and_an_auto_continuation_is_continued() -> Result<ExitCode, Failed>
{
    let run = Run::root();
    let store = run.port(SqliteOpener::new(Disk).in_memory::<StreamSchema>());
    let at = Wall::read("2026-12-03T12:00:00Z").ok_or("the start is not a time")?;
    let forks = [
        (
            "agent-a",
            r#"{"type":"user","uuid":"o1","parentUuid":"p0","isSidechain":true,"sessionId":"s","timestamp":"2026-12-03T10:00:00.000Z","turnOrigin":"auto_continuation","message":{"role":"user","content":"Carry on."}}
{"type":"assistant","uuid":"a1","parentUuid":"o1","isSidechain":true,"sessionId":"s","timestamp":"2026-12-03T10:00:05.000Z","message":{"id":"m1","model":"claude-opus-5-5","usage":{"input_tokens":1,"output_tokens":1},"content":[{"type":"text","text":"One."}]}}
"#,
        ),
        (
            "agent-b",
            r#"{"type":"user","uuid":"o1","parentUuid":"p0","isSidechain":true,"sessionId":"s","timestamp":"2026-12-03T10:00:00.000Z","turnOrigin":"auto_continuation","message":{"role":"user","content":"Carry on."}}
{"type":"assistant","uuid":"b1","parentUuid":"o1","isSidechain":true,"sessionId":"s","timestamp":"2026-12-03T10:00:07.000Z","message":{"id":"m2","model":"claude-opus-5-5","usage":{"input_tokens":1,"output_tokens":1},"content":[{"type":"text","text":"Two."}]}}
"#,
        ),
    ];
    let _filed: Vec<Written> = forks
        .into_iter()
        .map(|(session, lines)| -> Result<Written, Failed> {
            let named = SessionId::try_new(session.to_owned())?;
            let read = Read::complete(lines.as_bytes(), Cursor::default())?;
            Ok(store.committed(Commit::of(SessionRecords::read(&named, &read, Reach::Workspace)))?)
        })
        .collect::<Result<_, _>>()?;
    let fetch = Fetch(DayCalls::from(None));
    let Asked::Fetched(statement) = fetch.asked(at) else { return Err("a fetch asks the store for rows".into()) };
    let calls = fetch.heard(&Answered::Rows(store.fetched(statement)), at)?;
    let opened: Vec<(String, Option<String>, Option<Trigger>)> = calls
        .iter()
        .map(|call| (call.session().to_string(), call.opening().map(ToString::to_string), call.trigger()))
        .collect();
    let continued = |session: &str| (session.to_owned(), Some("o1".to_owned()), Some(Trigger::Continued));
    Passed::equal(&opened, &vec![continued("agent-a"), continued("agent-b")])
}

#[test]
fn a_committed_batch_lands_in_the_store_and_a_fetch_reads_it_back() -> Result<ExitCode, Failed> {
    let run = Run::root();
    let store = run.port(SqliteOpener::new(Disk).in_memory::<StreamSchema>());
    let at = Wall::read("2026-12-02T00:00:00Z").ok_or("the start is not a time")?;
    let task = Body::try_new("worker".to_owned())?;
    let written = store.committed(Commit::of(Overran::from(vec![task.clone()])));
    let fetch = Fetch(Overruns);
    let Asked::Fetched(statement) = fetch.asked(at) else { return Err("a fetch asks the store for rows".into()) };
    let heard = fetch.heard(&Answered::Rows(store.fetched(statement)), at);
    Passed::equal(&(written, heard), &(Ok(Written::new(1)), Ok(vec![task])))
}
