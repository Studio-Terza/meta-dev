use std::collections::BTreeSet;
use std::process::ExitCode;
use test_failure::{Failed, Passed};

use design_messages::StreamSchema;
use digest_ports::Digested;
use file_ports::{Disk, Files, Kind, Location, Naming, Renaming, Size};
use json_ports::Json;
use machine::{Commit, ReadFrom, Refusal};
use newtype::{Count, Newtype};
use port_core::{Port, Run};
use port_derive::Op;
use sqlite_ports::{Described, Sqlite, SqliteOpener};
use store_derive::Statement;
use store_ports::{Batch, Busy, Execute, Lock, Opens, Schema, Statement, StoreFailure, Write, Written};
use tempfile::TempDir;
use transcript_ports::{ReadTo, SessionCursors, SessionId};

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

    fn store(&self) -> Location {
        Location::from(self.directory.path()).join(".meta").join("design.sqlite")
    }

    fn shelved(folder: &Location) -> Result<Vec<Location>, Failed> {
        let listed: BTreeSet<Location> = Disk.entries(folder)?.into_iter().collect();
        Ok(listed.into_iter().collect())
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
    let written = store.ask(Write::new(Commit::of(Resumed))).map_err(Refusal::said);
    Passed::equal(&(written, Place::position(&store)?), &(Ok(Written::new(Count::ONE)), Place::at(7)))
}
