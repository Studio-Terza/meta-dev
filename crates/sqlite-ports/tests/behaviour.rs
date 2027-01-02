use std::process::ExitCode;
use test_failure::{Failed, Passed};

use design_messages::StreamSchema;
use digest_ports::Digested;
use file_ports::{Disk, Files, Location, Renaming, Size};
use json_ports::Json;
use machine::{Crew, Fetch, FileOf, ReadFrom, Request};
use newtype::{Count, Newtype};
use sqlite_ports::{Described, Sqlite};
use store_derive::Statement;
use store_ports::{Batch, Execute, Schema, Statement, Store, StoreFailure, Written};
use tempfile::TempDir;
use transcript_ports::{ReadTo, SessionCursors, SessionId};

struct Resumed;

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
    fn written(&self, statements: &mut impl Execute) -> Result<Written, StoreFailure> {
        statements.written([Seventh.prepared()?])
    }
}

impl Batch for HalfWritten {
    fn written(&self, statements: &mut impl Execute) -> Result<Written, StoreFailure> {
        statements.written([Seventh.prepared()?, Seventh.prepared()?])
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

    fn opened<S: Schema>(&self) -> Sqlite {
        Sqlite::file::<S>(&self.store())
    }

    fn position(store: Sqlite) -> Result<ReadFrom, Failed> {
        let from = ReadTo::from("s".parse::<SessionId>()?);
        let held = Fetch::new(SessionCursors).answer(&Crew::new(store))?;
        Ok(from.resumed(&held).reading(&FileOf::from(Location::default())))
    }

    fn at(position: u64) -> ReadFrom {
        ReadFrom::new(Location::default(), Size::new(position))
    }
}

#[test]
fn a_store_for_another_schema_has_its_own_file_and_a_failing_batch_leaves_both_as_they_were() -> Result<ExitCode, Failed>
{
    let place = Place::new()?;
    assert_eq!(place.opened::<StreamSchema>().written(&Resumed)?, Written::new(Count::of([Resumed])));
    let altered = place.opened::<Altered>();
    let refused = altered.written(&HalfWritten).map_err(|failure| failure.to_string());
    let unique = "a store statement failed: UNIQUE constraint failed: cursors.session";
    assert_eq!(refused, Err(unique.to_owned()));
    assert_eq!(Place::position(altered)?, Place::at(0));
    assert_eq!(place.opened::<Altered>().written(&Resumed)?, Written::new(Count::of([Resumed])));
    assert_eq!(Place::position(place.opened::<StreamSchema>())?, Place::at(7));
    let moved = ReadTo::from("s".parse::<SessionId>()?).moved(Size::new(9)).ok_or("the cursor moved")?;
    assert_eq!(place.opened::<StreamSchema>().written(&moved.prepared()?)?, Written::changed(1)?);
    assert_eq!(Place::position(place.opened::<StreamSchema>())?, Place::at(9));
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
        test_failure::Golden::read("tests/described.json")?.checked(shown),
    ])
}
