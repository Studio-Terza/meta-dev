use digest_ports::Digested;
use file_ports::Location;
use json_derive::Ours;
use newtype::Newtype;
use newtype_derive::{Newtype, Serialize};
use rusqlite::{Connection, Statement};
use store_ports::StoreFailure;

use super::failed::{Unbuilt, Unexecuted, Unopened};

#[derive(Debug, serde::Serialize, Ours)]
pub struct Described {
    query: Sql,
    describe: Description,
}

#[derive(Newtype, Serialize, Debug)]
struct Sql(String);

#[derive(Debug, serde::Serialize, Ours)]
struct Description {
    columns: Vec<Column>,
    parameters: Parameters,
    nullable: Vec<Nullable>,
}

#[derive(Debug, serde::Serialize, Ours)]
struct Column {
    name: Name,
    type_info: Storage,
}

#[derive(Newtype, Serialize, Debug)]
struct Name(String);

#[derive(Newtype, Serialize, Clone, Copy, Debug)]
struct Nullable(Option<bool>);

#[derive(Newtype, Serialize, Clone, Copy, Debug)]
struct Count(usize);

#[derive(Clone, Copy, Debug, serde::Serialize, Ours)]
enum Storage {
    Integer,
    Real,
    Text,
    Blob,
    Null,
}

#[derive(Debug, serde::Serialize, Ours)]
enum Parameters {
    Right(Count),
}

impl Described {
    pub fn all(schema: &str, queries: &[&str]) -> Result<Vec<Described>, StoreFailure> {
        let connection = Connection::open_in_memory().map_err(Unopened::from)?;
        connection.execute_batch(schema).map_err(Unbuilt::from)?;
        queries
            .iter()
            .map(|query| {
                let statement = connection.prepare(query).map_err(Unexecuted::from)?;
                let describe = Description::of(&statement).map_err(Unexecuted::from)?;
                Ok(Described { query: Sql::new((*query).to_owned()), describe })
            })
            .collect()
    }

    #[must_use]
    pub fn cached(&self) -> Location {
        Location::from(format!("query-{}.json", Digested::of(self.query.0.as_bytes())))
    }
}

impl Description {
    fn of(statement: &Statement<'_>) -> Result<Description, rusqlite::Error> {
        let described = (0..statement.column_count())
            .map(|at| {
                let name = Name::new(statement.column_name(at)?.to_owned());
                let origin = statement.column_metadata(at)?;
                let declared = origin.and_then(|(_, _, _, declared, _, _, _, _)| declared);
                let type_info = declared.map_or(Storage::Null, |spelled| Storage::of(spelled.to_bytes()));
                let nullable = Nullable::new(origin.map(|(_, _, _, _, _, not_null, _, _)| !not_null));
                Ok((Column { name, type_info }, nullable))
            })
            .collect::<Result<Vec<(Column, Nullable)>, rusqlite::Error>>()?;
        let (columns, nullable) = described.into_iter().unzip();
        Ok(Description { columns, parameters: Parameters::Right(Count::new(statement.parameter_count())), nullable })
    }
}

impl Storage {
    fn of(declared: &[u8]) -> Storage {
        match declared.to_ascii_uppercase().as_slice() {
            b"INTEGER" | b"INT" => Storage::Integer,
            b"REAL" => Storage::Real,
            b"TEXT" => Storage::Text,
            b"BLOB" => Storage::Blob,
            _ => Storage::Null,
        }
    }
}
