use failure_derive::Embedded;
use std::collections::BTreeSet;
use std::fmt::Debug;
use std::time::{Duration, SystemTime};
use test_failure::{Drawn, Embedded, Failed, Passed, Scratch};

use design_messages::{DayCalls, Overran, Overruns, Reach, SessionCursors, SessionRecords, StreamSchema};
use file_ports::{Bytes, Disk, Filed, Files, Kind, Location, Moment, Naming, Renaming, Text};
use gh_ports::{CheckName, PullNumber};
use invariants::{Ignoring, ignored};
use json_ports::Json;
use machine::{Answered, Asked, Commit, Fetch, Refusal, Request};
use number_ports::Count;
use port_core::{Port, Run};
use port_derive::Op;
use sqlite_ports::{Described, Sqlite, SqliteOpener};
use store_derive::{Schema, Statement};
use store_ports::{
    Batch, Busy, Column, ColumnFailure, Execute, Lock, Opens, Read as Reading, Schema, Statement, StoreFailure, Write,
    Written,
};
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

#[derive(Schema)]
#[schema("altered.sql")]
struct Altered;

#[derive(Embedded)]
#[embedded("described.json")]
struct Goldens;

struct Place {
    directory: Scratch,
}

impl Place {
    fn new() -> Result<Place, Failed> {
        Scratch::made().map(|directory| Place { directory })
    }

    fn store(&self) -> Location {
        self.directory.root().join(".meta").join("design.sqlite")
    }

    fn shards(&self) -> Result<Vec<Location>, Failed> {
        Place::shelved(&self.store().renamed(&Renaming::Extension(Text::default())))
    }

    fn shelved(folder: &Location) -> Result<Vec<Location>, Failed> {
        let listed: BTreeSet<Location> = Disk.entries(folder)?.into_iter().collect();
        Ok(listed.into_iter().collect())
    }

    fn aged(files: &[Location], ago: Duration) -> Result<Vec<Filed>, Failed> {
        let then = Moment::from(SystemTime::from(Moment::from(Wall::now())) - ago);
        files.iter().map(|file| Ok(Disk.retouch(file, then)?)).collect()
    }

    fn opened<S: Schema>(&self) -> <SqliteOpener<Disk> as Opens>::Store {
        SqliteOpener::new(Disk).file::<S>(self.store())
    }

    fn cursor(store: &Port<'_, Sqlite<Disk>>) -> Result<Cursor, Failed> {
        Ok(store.ask(Reading(SessionCursors))?.resuming(&SessionId::try_new(Text::from("s"))?))
    }
}

#[test]
fn a_store_opens_lazily_and_creates_its_directory_on_the_first_op() -> Result<Passed, Failed> {
    let place = Place::new()?;
    let run = Run::root();
    let store = run.port(place.opened::<StreamSchema>());
    assert_eq!(Disk.kind(&place.store()), Kind::Missing);
    assert_eq!(store.ask(Write(Resumed))?, Written::new(Count::new(1)));
    assert_eq!(Disk.kind(&place.store()), Kind::Missing);
    let [stamped] = <[Location; 1]>::try_from(place.shards()?).map_err(|found| format!("{found:?}"))?;
    let shelved = Place::shelved(&stamped)?;
    let names: Vec<String> =
        shelved.iter().filter_map(|file| file.name(Naming::Whole)).map(|name| name.to_string()).collect();
    Passed::equal(names.as_slice(), &["design.sqlite", "design.sqlite-shm", "design.sqlite-wal"].map(String::from))
}

#[test]
fn reopening_a_store_under_its_own_schema_keeps_its_rows() -> Result<Passed, Failed> {
    let place = Place::new()?;
    let run = Run::root();
    assert_eq!(run.port(place.opened::<StreamSchema>()).ask(Write(Resumed))?, Written::new(Count::new(1)));
    let reopened = run.port(place.opened::<StreamSchema>());
    Passed::equal(&Place::cursor(&reopened)?, &Cursor::new(Offset::try_new(7)?))
}

#[test]
fn a_store_for_another_schema_has_its_own_file_and_neither_empties_the_other() -> Result<Passed, Failed> {
    let place = Place::new()?;
    let run = Run::root();
    assert_eq!(run.port(place.opened::<StreamSchema>()).ask(Write(Resumed))?, Written::new(Count::new(1)));
    let altered = run.port(place.opened::<Altered>());
    assert_eq!(Place::cursor(&altered)?, Cursor::default());
    assert_eq!(altered.ask(Write(Resumed))?, Written::new(Count::new(1)));
    let restored = run.port(place.opened::<StreamSchema>());
    assert_eq!(Place::cursor(&restored)?, Cursor::new(Offset::try_new(7)?));
    Passed::equal(&place.shards()?.len(), &2)
}

#[test]
fn opening_a_store_deletes_other_schemas_stores_and_the_unstamped_one_once_unused_for_a_day() -> Result<Passed, Failed>
{
    let place = Place::new()?;
    let run = Run::root();
    assert_eq!(run.port(place.opened::<Altered>()).ask(Write(Resumed))?, Written::new(Count::new(1)));
    let [altered] = <[Location; 1]>::try_from(place.shards()?).map_err(|found| format!("{found:?}"))?;
    let unstamped = [place.store(), place.store().renamed(&Renaming::Extension(Text::from("sqlite-wal")))];
    let written = unstamped.iter().map(|file| Disk.write(file, Bytes::default())).find(Result::is_err);
    written.transpose()?;
    let lately = Duration::from_hours(1);
    Place::aged(&Place::shelved(&altered)?, lately)?;
    Place::aged(&unstamped, lately)?;
    assert_eq!(run.port(place.opened::<StreamSchema>()).ask(Write(Resumed))?, Written::new(Count::new(1)));
    assert!(Disk.kind(&altered) != Kind::Missing && unstamped.iter().all(|file| Disk.kind(file) != Kind::Missing));
    let unused = Duration::from_hours(48);
    Place::aged(&Place::shelved(&altered)?, unused)?;
    Place::aged(&unstamped, unused)?;
    let reopened = run.port(place.opened::<StreamSchema>());
    assert_eq!(Place::cursor(&reopened)?, Cursor::new(Offset::try_new(7)?));
    assert!(Disk.kind(&altered) == Kind::Missing && unstamped.iter().all(|file| Disk.kind(file) == Kind::Missing));
    Passed::equal(&place.shards()?.len(), &1)
}

#[test]
fn a_failing_statement_rolls_back_the_whole_batch() -> Result<Passed, Failed> {
    let run = Run::root();
    let store = run.port(SqliteOpener::new(Disk).in_memory::<StreamSchema>());
    assert!(store.ask(Write(HalfWritten)).is_err());
    Passed::equal(&Place::cursor(&store)?, &Cursor::default())
}

#[test]
fn a_held_lock_refuses_other_file_handles_until_it_ends_and_a_second_memory_lock_until_dropped()
-> Result<Passed, Failed> {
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
    fn back<Value: Column<Raw: Clone + Debug + PartialEq>>(raw: Value::Raw) -> Result<Passed, Failed> {
        let read = Value::from_raw(raw.clone()).ignoring(Ignored::Unread);
        Passed::equal(&read.map(|held| held.raw()), &Some(raw))
    }
}

#[test]
fn every_column_reads_back_and_refuses_what_it_cannot_hold() -> Result<Passed, Failed> {
    let held = Drawn::of((Drawn::of("[a-z0-9]{1,12}"), Drawn::of("[a-z0-9 ]{0,12}").maybe(), 0..=i64::MAX));
    let read = Passed::always(&held, |(named, said, offset)| {
        Passed::all([
            Stored::back::<Uuid>(named.clone()),
            Stored::back::<SessionId>(named.clone()),
            Stored::back::<Instant>(named.clone()),
            Stored::back::<Body>(named.clone()),
            Stored::back::<Offset>(offset),
            Stored::back::<Option<Body>>(said),
            Stored::back::<TaskId>(named),
        ])
    });
    let unfit = Drawn::of((Drawn::of("[a-z]{0,3}[A-Z ]{1,3}"), i64::MIN..0));
    let refused = Passed::always(&unfit, |(misspelled, negative)| {
        Passed::equal(
            &(
                matches!(Authorship::from_raw(misspelled), Err(ColumnFailure::Misspelled(_))),
                matches!(Offset::from_raw(negative), Err(ColumnFailure::Refused(_))),
            ),
            &(true, true),
        )
    });
    Passed::all([read, refused])
}

#[test]
fn every_named_column_reads_back_as_its_variant() -> Result<Passed, Failed> {
    Passed::all([Authorship::Owner, Authorship::Lead].map(|author| Stored::back::<Authorship>(author.raw())))
}

#[test]
fn a_pull_number_and_a_check_name_read_back_and_refuse_zero_blank_and_control_characters() -> Result<Passed, Failed> {
    Stored::back::<PullNumber>(2)?;
    Stored::back::<CheckName>("CI / test (macos)".to_owned())?;
    assert!(matches!(PullNumber::from_raw(0), Err(ColumnFailure::Unfit(_))));
    assert!(matches!(PullNumber::from_raw(-1), Err(ColumnFailure::Unfit(_))));
    Passed::all(["", "ci\ntest", "\u{7f}"].map(|refused| {
        Passed::equal(&matches!(CheckName::from_raw(refused.to_owned()), Err(ColumnFailure::Refused(_))), &true)
    }))
}

#[test]
fn forked_transcripts_sharing_an_opening_each_keep_it_and_an_auto_continuation_is_continued() -> Result<Passed, Failed>
{
    let run = Run::root();
    let store = run.port(SqliteOpener::new(Disk).in_memory::<StreamSchema>());
    let at: Wall = "2026-12-03T12:00:00Z".parse()?;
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
            let named = SessionId::try_new(Text::from(session))?;
            let read = Read::complete(&Bytes::from(lines), Cursor::default());
            let records = SessionRecords::read(&named, &read, Reach::Workspace);
            Ok(store.ask(Write(Commit::of(records)))?)
        })
        .collect::<Result<_, _>>()?;
    let fetch = Fetch(DayCalls::from(None));
    let Asked::Fetched(statement) = fetch.asked(at) else { return Err("a fetch asks the store for rows".into()) };
    let calls = fetch.heard(&Answered::Rows(store.ask(Reading(statement)).map_err(Refusal::said)), at)?;
    let opened: Vec<(String, Option<String>, Option<Trigger>)> = calls
        .iter()
        .map(|call| {
            let session = call.made(|_message, session, _at, _model| session.to_string());
            call.placed(|_place, opening, trigger, _elapsed| (session, opening.map(ToString::to_string), trigger))
        })
        .collect();
    let continued = |session: &str| (session.to_owned(), Some("o1".to_owned()), Some(Trigger::Continued));
    Passed::equal(&opened, &vec![continued("agent-a"), continued("agent-b")])
}

#[test]
fn every_query_is_described_with_the_storage_and_nullability_its_schema_declares() -> Result<Passed, Failed> {
    let schema = Text::from(
        "CREATE TABLE held (counted INTEGER NOT NULL, whole INT, measured REAL, said TEXT NOT NULL, \
         held BLOB, anything ANY) STRICT;",
    );
    let queries = [
        "SELECT counted, whole, measured, said, held, anything FROM held WHERE counted = ?1 AND said = ?2",
        "SELECT count(*) FROM held",
    ]
    .map(Text::from);
    let described = Described::all(&schema, &queries.each_ref())?;
    let shown = Json::Pretty.written(&described)?;
    Goldens::tree().golden(&Location::from("described.json")).checked(shown)
}

#[test]
fn a_committed_batch_lands_in_the_store_and_a_fetch_reads_it_back() -> Result<Passed, Failed> {
    let run = Run::root();
    let store = run.port(SqliteOpener::new(Disk).in_memory::<StreamSchema>());
    let at: Wall = "2026-12-02T00:00:00Z".parse()?;
    let task = Body::try_new(Text::from("worker"))?;
    let written = store.ask(Write(Commit::of(Overran::from(vec![task.clone()])))).map_err(Refusal::said);
    let fetch = Fetch(Overruns);
    let Asked::Fetched(statement) = fetch.asked(at) else { return Err("a fetch asks the store for rows".into()) };
    let heard = fetch.heard(&Answered::Rows(store.ask(Reading(statement)).map_err(Refusal::said)), at);
    Passed::equal(&(written, heard), &(Ok(Written::new(Count::new(1))), Ok(vec![task])))
}
