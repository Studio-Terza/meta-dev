use file_ports::Text;
use newtype::Wrapping;
use number_ports::Count;
use rusqlite::types::{FromSql, FromSqlError, FromSqlResult, ToSql, ToSqlOutput, ValueRef};
use rusqlite::{Connection, Error, Result as Queried, Row, params_from_iter};
use store_ports::{Execute, Fetches, Integer, Sql, StoreFailure, Value, Written};

use super::super::failed::Unexecuted;

#[derive(Debug)]
pub(in super::super) struct Connected<'run>(&'run Connection);

#[derive(Debug)]
struct Cell(Value);

#[derive(Debug)]
struct Celled(Vec<Value>);

impl<'run> From<&'run Connection> for Connected<'run> {
    fn from(connection: &'run Connection) -> Connected<'run> {
        Connected(connection)
    }
}

impl FromSql for Cell {
    fn column_result(stored: ValueRef<'_>) -> FromSqlResult<Cell> {
        match stored {
            ValueRef::Null => Ok(Cell(Value::Null)),
            ValueRef::Integer(integer) => Ok(Cell(Value::Integer(Integer::new(integer)))),
            ValueRef::Text(_) => Ok(Cell(Value::Text(Text::from(stored.as_str()?)))),
            ValueRef::Real(_) | ValueRef::Blob(_) => Err(FromSqlError::InvalidType),
        }
    }
}

impl ToSql for Cell {
    fn to_sql(&self) -> Queried<ToSqlOutput<'_>> {
        Ok(ToSqlOutput::Borrowed(match &self.0 {
            Value::Null => ValueRef::Null,
            Value::Integer(integer) => ValueRef::Integer(integer.taken()),
            Value::Text(text) => ValueRef::from(text.as_ref()),
        }))
    }
}

impl TryFrom<&Row<'_>> for Celled {
    type Error = Error;

    fn try_from(row: &Row<'_>) -> Result<Celled, Error> {
        let cells = (0..row.as_ref().column_count()).map(|at| row.get(at).map(|Cell(value)| value));
        cells.collect::<Result<Vec<Value>, Error>>().map(Celled)
    }
}

impl Fetches for Connected<'_> {
    fn fetched(&mut self, sql: Sql, arguments: Vec<Value>) -> Result<Vec<Vec<Value>>, StoreFailure> {
        let mut statement = self.0.prepare_cached(sql.into()).map_err(Unexecuted::from)?;
        let bound = params_from_iter(arguments.into_iter().map(Cell));
        let rows = statement.query_map(bound, |row| Celled::try_from(row)).map_err(Unexecuted::from)?;
        rows.map(|row| Ok(row.map_err(Unexecuted::from)?.0)).collect()
    }
}

impl Execute for Connected<'_> {
    fn executed(&mut self, sql: Sql, arguments: Vec<Value>) -> Result<Written, StoreFailure> {
        let mut statement = self.0.prepare_cached(sql.into()).map_err(Unexecuted::from)?;
        let bound = params_from_iter(arguments.into_iter().map(Cell));
        Ok(Written::new(Count::new(statement.execute(bound).map_err(Unexecuted::from)?)))
    }
}
