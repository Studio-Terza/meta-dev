use newtype::Newtype;
use rusqlite::types::{Value as Stored, ValueRef};
use rusqlite::{Connection, Row, params_from_iter};
use store_ports::{Argument, Bind, ColumnFailure, Execute, Fetches, StoreFailure, Value, Written};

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

    pub(super) fn connection(&self) -> &'run Connection {
        self.connection
    }

    fn row(row: &Row<'_>) -> rusqlite::Result<Result<Vec<Value>, StoreFailure>> {
        let count = row.as_ref().column_count();
        (0..count)
            .map(|index| row.get_ref(index).map(Bound::read))
            .collect::<rusqlite::Result<Result<Vec<Value>, StoreFailure>>>()
    }
}

impl Bound {
    fn arguments(arguments: Vec<Argument>) -> Vec<Stored> {
        arguments.into_iter().map(Argument::bound::<Bound>).collect()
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

impl Bind for Bound {
    type Bound = Stored;

    fn null() -> Stored {
        Stored::Null
    }

    fn integer(integer: i64) -> Stored {
        Stored::Integer(integer)
    }

    fn text(text: String) -> Stored {
        Stored::Text(text)
    }
}

impl Fetches for Connected<'_> {
    fn fetched(&mut self, sql: &'static str, arguments: Vec<Argument>) -> Result<Vec<Vec<Value>>, StoreFailure> {
        let mut statement = self.connection.prepare_cached(sql).map_err(Unexecuted::from)?;
        let rows = statement
            .query_map(params_from_iter(Bound::arguments(arguments)), Connected::row)
            .map_err(Unexecuted::from)?;
        rows.map(|row| row.map_err(Unexecuted::from).map_err(StoreFailure::from).and_then(|values| values)).collect()
    }
}

impl Execute for Connected<'_> {
    fn executed(&mut self, sql: &'static str, arguments: Vec<Argument>) -> Result<Written, StoreFailure> {
        let mut statement = self.connection.prepare_cached(sql).map_err(Unexecuted::from)?;
        let changed = statement.execute(params_from_iter(Bound::arguments(arguments))).map_err(Unexecuted::from)?;
        Ok(Written::new(changed))
    }
}
