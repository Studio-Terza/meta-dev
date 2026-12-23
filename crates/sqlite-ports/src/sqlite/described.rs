use std::ffi::CStr;

use file_ports::Text;
use json_derive::Ours;
use json_ports::Switch;
use number_ports::Count;
use rusqlite::{Connection, Error, Statement};
use store_ports::StoreFailure;

use super::failed::{Unbuilt, Unexecuted, Unopened};

#[derive(Debug, serde::Serialize, Ours)]
pub struct Described {
    query: Text,
    describe: Description,
}

#[derive(Debug, serde::Serialize, Ours)]
struct Description {
    columns: Vec<Column>,
    parameters: Parameters,
    nullable: Vec<Option<Switch>>,
}

#[derive(Debug, serde::Serialize, Ours)]
struct Column {
    name: Text,
    type_info: Storage,
}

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
    pub fn all(schema: &Text, queries: &[&Text]) -> Result<Vec<Described>, StoreFailure> {
        let connection = Connection::open_in_memory().map_err(Unopened::from)?;
        connection.execute_batch(schema.as_ref()).map_err(Unbuilt::from)?;
        queries
            .iter()
            .map(|query| {
                let statement = connection.prepare(query.as_ref()).map_err(Unexecuted::from)?;
                let describe = Description::try_from(&statement).map_err(Unexecuted::from)?;
                Ok(Described { query: Text::clone(query), describe })
            })
            .collect()
    }
}

impl TryFrom<&Statement<'_>> for Description {
    type Error = Error;

    fn try_from(statement: &Statement<'_>) -> Result<Description, Error> {
        let described = (0..statement.column_count())
            .map(|at| {
                let name = Text::from(statement.column_name(at)?);
                let origin = statement.column_metadata(at)?;
                let declared = origin.and_then(|(_, _, _, declared, _, _, _, _)| declared);
                let type_info = declared.map_or(Storage::Null, Storage::from);
                let nullable = origin.map(|(_, _, _, _, _, not_null, _, _)| Switch::from(!not_null));
                Ok((Column { name, type_info }, nullable))
            })
            .collect::<Result<Vec<(Column, Option<Switch>)>, Error>>()?;
        let (columns, nullable) = described.into_iter().unzip();
        Ok(Description { columns, parameters: Parameters::Right(Count::new(statement.parameter_count())), nullable })
    }
}

impl From<&CStr> for Storage {
    fn from(declared: &CStr) -> Storage {
        match declared.to_bytes().to_ascii_uppercase().as_slice() {
            b"INTEGER" | b"INT" => Storage::Integer,
            b"REAL" => Storage::Real,
            b"TEXT" => Storage::Text,
            b"BLOB" => Storage::Blob,
            _ => Storage::Null,
        }
    }
}
