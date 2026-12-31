use std::process::ExitCode;
use test_failure::{Failed, Passed};

use design_messages::StreamSchema;
use digest_ports::Digested;
use file_ports::{Disk, Files, Location, Renaming, Size};
use json_ports::Json;
use machine::ReadFrom;
use newtype::{Count, Newtype};
use port_core::{Port, Run};
use port_derive::Op;
use sqlite_ports::{Described, Sqlite, SqliteOpener};
use store_derive::Statement;
use store_ports::{Batch, Execute, Opens, Schema, Statement, StoreFailure, Write, Written};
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
        statements.written([Seventh.prepared(), Seventh.prepared()])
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
fn a_store_for_another_schema_has_its_own_file_and_a_failing_batch_leaves_both_as_they_were() -> Result<ExitCode, Failed>
{
    let place = Place::new()?;
    let run = Run::root();
    assert_eq!(run.port(place.opened::<StreamSchema>()).ask(Write::new(Resumed))?, Written::new(Count::ONE));
    let altered = run.port(place.opened::<Altered>());
    assert!(altered.ask(Write::new(HalfWritten)).is_err());
    assert_eq!(Place::position(&altered)?, Place::at(0));
    assert_eq!(altered.ask(Write::new(Resumed))?, Written::new(Count::ONE));
    let restored = run.port(place.opened::<StreamSchema>());
    assert_eq!(Place::position(&restored)?, Place::at(7));
    Passed::equal(&Disk.entries(&place.store().renamed(Renaming::Extension("")))?.len(), &2)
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
