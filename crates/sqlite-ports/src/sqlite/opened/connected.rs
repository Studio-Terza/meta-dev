use rusqlite::types::{ToSqlOutput, ValueRef};
use rusqlite::{Connection, Row, params_from_iter};
use store_ports::{Argument, ColumnFailure, Execute, Fetches, Sql, StoreFailure, Value, Written};

use super::super::failed::Unexecuted;

#[derive(Debug)]
pub(in super::super) struct Connected<'run> {
    connection: &'run Connection,
}

#[derive(Debug)]
struct Bound;

impl<'run> Connected<'run> {
    pub(super) fn over(connection: &'run Connection) -> Connected<'run> {
        Connected { connection }
    }

    fn row(row: &Row<'_>) -> rusqlite::Result<Result<Vec<Value>, StoreFailure>> {
        let count = row.as_ref().column_count();
        (0..count)
            .map(|index| row.get_ref(index).map(Bound::read))
            .collect::<rusqlite::Result<Result<Vec<Value>, StoreFailure>>>()
    }
}

impl Bound {
    fn argument(argument: &Argument) -> ToSqlOutput<'_> {
        ToSqlOutput::Borrowed(match argument {
            Argument::Null => ValueRef::Null,
            Argument::Integer(integer) => ValueRef::Integer(*integer),
            Argument::Text(text) => ValueRef::Text(text.as_bytes()),
        })
    }

    fn read(stored: ValueRef<'_>) -> Result<Value, StoreFailure> {
        match stored {
            ValueRef::Null => Ok(Value::Null),
            ValueRef::Integer(integer) => Ok(Value::Integer(integer)),
            ValueRef::Real(real) => Ok(Value::Real(real)),
            ValueRef::Text(text) => String::from_utf8(text.to_vec())
                .map(Value::Text)
                .map_err(|_unreadable| StoreFailure::from(ColumnFailure::Mistyped)),
            ValueRef::Blob(blob) => Ok(Value::Blob(blob.to_vec())),
        }
    }
}

impl Fetches for Connected<'_> {
    fn fetched(&mut self, sql: Sql, arguments: &[Argument]) -> Result<Vec<Vec<Value>>, StoreFailure> {
        let mut statement = self.connection.prepare_cached(&sql.to_string()).map_err(Unexecuted::from)?;
        let bound = params_from_iter(arguments.iter().map(Bound::argument));
        let rows = statement.query_map(bound, Connected::row).map_err(Unexecuted::from)?;
        rows.map(|row| row.map_err(Unexecuted::from).map_err(StoreFailure::from).and_then(|values| values)).collect()
    }
}

impl Execute for Connected<'_> {
    fn executed(&mut self, sql: Sql, arguments: &[Argument]) -> Result<Written, StoreFailure> {
        let mut statement = self.connection.prepare_cached(&sql.to_string()).map_err(Unexecuted::from)?;
        let bound = params_from_iter(arguments.iter().map(Bound::argument));
        let changed = statement.execute(bound).map_err(Unexecuted::from)?;
        Ok(Written::changed(changed)?)
    }
}
