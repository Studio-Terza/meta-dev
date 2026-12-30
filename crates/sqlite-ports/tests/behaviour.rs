use std::collections::BTreeSet;
use std::fmt::Debug;
use std::process::ExitCode;
use std::time::{Duration, SystemTime};
use test_failure::{Drawn, Failed, Passed};

use design_messages::{Overran, Overruns, Reach, SessionRecords, StreamSchema};
use digest_ports::Digested;
use file_ports::{Bytes, Disk, Filed, Files, Kind, Location, Naming, Renaming, Size};
use gh_ports::PullNumber;
use invariants::{Ignoring, ignored};
use json_ports::Json;
use machine::{Commit, ReadFrom, Refusal};
use newtype::{Count, Newtype};
use port_core::{Port, Run};
use port_derive::Op;
use sqlite_ports::{Described, Sqlite, SqliteOpener};
use store_derive::{Columns, Statement};
use store_ports::{
    Argument, Batch, Busy, Column, ColumnFailure, Execute, Fetches, Lock, Opens, Query, Schema, Statement,
    StorageClass, StoreFailure, Value, Values, Write, Written,
};
use tempfile::TempDir;
use timer_ports::Wall;
use transcript_ports::{Authorship, Body, Instant, ReadTo, SessionCursors, SessionId, TaskId, Trigger, Uuid};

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

#[derive(Clone, Copy, Op)]
struct Opened;

#[derive(Columns)]
struct OpenedRow {
    session: SessionId,
    uuid: Uuid,
    trigger: Trigger,
}

#[derive(Statement)]
#[statement(
    r#"
SELECT
  session,
  uuid,
  trigger
FROM
  openings
ORDER BY
  session
"#,
    Row = OpenedRow
)]
struct AllOpened;

impl Query for Opened {
    type Rows = Vec<OpenedRow>;

    fn rows(self, statements: &mut impl Fetches) -> Result<Vec<OpenedRow>, StoreFailure> {
        statements.rows(AllOpened.prepared())
    }
}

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

    fn store(&self) -> Location {
        Location::from(self.directory.path()).join(".meta").join("design.sqlite")
    }

    fn shelved(folder: &Location) -> Result<Vec<Location>, Failed> {
        let listed: BTreeSet<Location> = Disk.entries(folder)?.into_iter().collect();
        Ok(listed.into_iter().collect())
    }

    fn aged(files: &[Location], ago: Duration) -> Result<Vec<Filed>, Failed> {
        let then = SystemTime::from(Wall::now()) - ago;
        files.iter().map(|file| Ok(Disk.retouch(file, then)?)).collect()
    }

    fn opened<S: Schema>(&self) -> <SqliteOpener<Disk> as Opens>::Store {
        SqliteOpener::new(Disk).file::<S>(self.store())
    }

    fn position(store: &Port<'_, Sqlite<Disk>>) -> Result<ReadFrom, Failed> {
        let from = ReadTo::from("s".parse::<SessionId>()?);
        Ok(from.resumed(&store.ask(store_ports::Read::new(SessionCursors))?).reading(Location::default()))
    }

    fn at(position: u64) -> ReadFrom {
        ReadFrom::new(Location::default(), Size::new(position))
    }
}

#[test]
fn a_store_opens_lazily_and_creates_its_directory_on_the_first_op() -> Result<ExitCode, Failed> {
    let place = Place::new()?;
    let run = Run::root();
    let store = run.port(place.opened::<StreamSchema>());
    assert_eq!(Disk.kind(&place.store()), Kind::Missing);
    assert_eq!(store.ask(Write::new(Resumed))?, Written::new(Count::ONE));
    assert_eq!(Disk.kind(&place.store()), Kind::Missing);
    let [stamped] = <[Location; 1]>::try_from(Place::shelved(&place.store().renamed(Renaming::Extension("")))?)
        .map_err(|found| format!("{found:?}"))?;
    let names: Vec<Location> = Place::shelved(&stamped)?.iter().filter_map(|file| file.name(Naming::Whole)).collect();
    Passed::equal(names.as_slice(), &["design.sqlite", "design.sqlite-shm", "design.sqlite-wal"].map(Location::from))
}

#[test]
fn reopening_a_store_under_its_own_schema_keeps_its_rows() -> Result<ExitCode, Failed> {
    let place = Place::new()?;
    let run = Run::root();
    assert_eq!(run.port(place.opened::<StreamSchema>()).ask(Write::new(Resumed))?, Written::new(Count::ONE));
    let reopened = run.port(place.opened::<StreamSchema>());
    Passed::equal(&Place::position(&reopened)?, &Place::at(7))
}

#[test]
fn a_store_for_another_schema_has_its_own_file_and_neither_empties_the_other() -> Result<ExitCode, Failed> {
    let place = Place::new()?;
    let run = Run::root();
    assert_eq!(run.port(place.opened::<StreamSchema>()).ask(Write::new(Resumed))?, Written::new(Count::ONE));
    let altered = run.port(place.opened::<Altered>());
    assert_eq!(Place::position(&altered)?, Place::at(0));
    assert_eq!(altered.ask(Write::new(Resumed))?, Written::new(Count::ONE));
    let restored = run.port(place.opened::<StreamSchema>());
    assert_eq!(Place::position(&restored)?, Place::at(7));
    Passed::equal(&Place::shelved(&place.store().renamed(Renaming::Extension("")))?.len(), &2)
}

#[test]
fn opening_a_store_deletes_other_schemas_stores_and_the_unstamped_one_once_unused_for_a_day() -> Result<ExitCode, Failed>
{
    let place = Place::new()?;
    let run = Run::root();
    assert_eq!(run.port(place.opened::<Altered>()).ask(Write::new(Resumed))?, Written::new(Count::ONE));
    let [altered] = <[Location; 1]>::try_from(Place::shelved(&place.store().renamed(Renaming::Extension("")))?)
        .map_err(|found| format!("{found:?}"))?;
    let unstamped = [place.store(), place.store().renamed(Renaming::Extension("sqlite-wal"))];
    let written = unstamped.iter().map(|file| Disk.write(file, Bytes::default())).find(Result::is_err);
    written.transpose()?;
    let lately = Duration::from_hours(1);
    Place::aged(&Place::shelved(&altered)?, lately)?;
    Place::aged(&unstamped, lately)?;
    assert_eq!(run.port(place.opened::<StreamSchema>()).ask(Write::new(Resumed))?, Written::new(Count::ONE));
    assert!(Disk.kind(&altered) != Kind::Missing && unstamped.iter().all(|file| Disk.kind(file) != Kind::Missing));
    let unused = Duration::from_hours(48);
    Place::aged(&Place::shelved(&altered)?, unused)?;
    Place::aged(&unstamped, unused)?;
    let reopened = run.port(place.opened::<StreamSchema>());
    assert_eq!(Place::position(&reopened)?, Place::at(7));
    assert!(Disk.kind(&altered) == Kind::Missing && unstamped.iter().all(|file| Disk.kind(file) == Kind::Missing));
    Passed::equal(&Place::shelved(&place.store().renamed(Renaming::Extension("")))?.len(), &1)
}

#[test]
fn a_failing_statement_rolls_back_the_whole_batch() -> Result<ExitCode, Failed> {
    let run = Run::root();
    let store = run.port(SqliteOpener::new(Disk).in_memory::<StreamSchema>());
    assert!(store.ask(Write::new(HalfWritten)).is_err());
    Passed::equal(&Place::position(&store)?, &Place::at(0))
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
    fn read<Held: Column<Raw: StorageClass>>(value: Value) -> Result<Option<Held>, ColumnFailure> {
        Values::from(vec![value]).possible().and_then(Option::from_raw)
    }

    fn kept<Held: Column<Raw: StorageClass> + PartialEq + Debug>(held: Option<Held>) -> Result<ExitCode, Failed> {
        let value = match held.argument()? {
            Argument::Null => Value::Null,
            Argument::Integer(integer) => Value::Integer(integer),
            Argument::Text(text) => Value::Text(text),
        };
        Passed::equal(&Stored::read(value).ignoring(Ignored::Unread), &Some(held))
    }
}

#[test]
fn every_column_reads_back_and_refuses_what_it_cannot_hold() -> Result<ExitCode, Failed> {
    let held = Drawn::of((
        Drawn::<Uuid>::any(),
        Drawn::<SessionId>::any(),
        Drawn::<Instant>::any(),
        Drawn::<Body>::any(),
        Drawn::<u32>::any(),
        Drawn::<Body>::any().maybe(),
        Drawn::<TaskId>::any(),
    ));
    let read = Passed::always(&held, |(uuid, session, instant, body, position, optional, task)| {
        Passed::all([
            Stored::kept(Some(uuid)),
            Stored::kept(Some(session)),
            Stored::kept(Some(instant)),
            Stored::kept(Some(body)),
            Stored::kept(Some(Size::new(u64::from(position)))),
            Stored::kept(optional),
            Stored::kept(Some(task)),
        ])
    });
    let unfit = Drawn::of((Drawn::of("[a-z]{0,3}[A-Z ]{1,3}"), i64::MIN..0));
    let refused = Passed::always(&unfit, |(misspelled, negative)| {
        Passed::equal(
            &(
                matches!(Stored::read::<Authorship>(Value::Text(misspelled)), Err(ColumnFailure::Misspelled(_))),
                matches!(Stored::read::<Size>(Value::Integer(negative)), Err(ColumnFailure::Refused(_))),
            ),
            &(true, true),
        )
    });
    Passed::all([read, refused])
}

#[test]
fn every_named_column_reads_back_as_its_variant() -> Result<ExitCode, Failed> {
    Passed::all([Authorship::Owner, Authorship::Lead].map(|author| Stored::kept(Some(author))))
}

#[test]
fn a_pull_number_reads_back_and_refuses_zero_and_what_is_too_large() -> Result<ExitCode, Failed> {
    let pull = Stored::read::<PullNumber>(Value::Integer(i64::from(u32::MAX)))?;
    assert_eq!(pull.argument()?, Argument::Integer(i64::from(u32::MAX)));
    let refused = [0, i64::from(u32::MAX) + 1].map(|number| {
        let read = Stored::read::<PullNumber>(Value::Integer(number));
        Passed::equal(&matches!(read, Err(ColumnFailure::Refused(_))), &true)
    });
    Passed::all(refused.into_iter().chain([Stored::kept(pull)]))
}

#[test]
fn forked_transcripts_sharing_an_opening_each_keep_it_and_an_auto_continuation_is_continued() -> Result<ExitCode, Failed>
{
    let run = Run::root();
    let store = run.port(SqliteOpener::new(Disk).in_memory::<StreamSchema>());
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
            let from = ReadTo::from(session.parse::<SessionId>()?);
            let read = from.complete(&Bytes::from(lines));
            let to = read.reached(&from).ok_or("a transcript with lines is read past its start")?;
            Ok(store.ask(Write::new(SessionRecords::new(read, to, Reach::Workspace)))?)
        })
        .collect::<Result<_, _>>()?;
    let opened: Vec<(String, String, Trigger)> = store
        .ask(store_ports::Read::new(Opened))?
        .into_iter()
        .map(|OpenedRow { session, uuid, trigger }| (session.to_string(), uuid.to_string(), trigger))
        .collect();
    let continued = |session: &str| (session.to_owned(), "o1".to_owned(), Trigger::Continued);
    Passed::equal(&opened, &vec![continued("agent-a"), continued("agent-b")])
}

#[test]
fn every_query_is_described_with_the_storage_and_nullability_its_schema_declares() -> Result<ExitCode, Failed> {
    let schema = "CREATE TABLE held (counted INTEGER NOT NULL, whole INT, measured REAL, said TEXT NOT NULL, \
                  held BLOB, anything ANY) STRICT;";
    let queries = [
        "SELECT counted, whole, measured, said, held, anything FROM held WHERE counted = ?1 AND said = ?2",
        "SELECT count(*) FROM held",
    ];
    let described = Described::all(schema, &queries)?;
    let shown = Json::Pretty.written(&described)?;
    let cached: Vec<Location> = described.iter().map(Described::cached).collect();
    let named = queries.map(|query| Location::from(format!("query-{}.json", Digested::of(query.as_bytes()))));
    Passed::all([
        Passed::equal(&cached, &Vec::from(named)),
        test_failure::golden!("tests/described.json").checked(shown),
    ])
}

#[test]
fn a_committed_batch_lands_in_the_store_and_a_query_reads_it_back() -> Result<ExitCode, Failed> {
    let run = Run::root();
    let store = run.port(SqliteOpener::new(Disk).in_memory::<StreamSchema>());
    let task = "worker".parse::<Body>()?;
    let overran: Overran = [task.clone()].into_iter().collect();
    let written = store.ask(Write::new(Commit::of(overran))).map_err(Refusal::said);
    let read = store.ask(store_ports::Read::new(Overruns))?;
    Passed::equal(&(written, read), &(Ok(Written::new(Count::ONE)), vec![task]))
}
