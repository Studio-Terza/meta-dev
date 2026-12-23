use std::fmt::Debug;
use std::vec;

use pipeline::Measure;
use port_derive::Protocol;

use crate::{ColumnFailure, Columns, Sql, StoreFailure, Value, Written};

pub trait Batch {
    type Failure: From<StoreFailure>;

    type Done: Measure;

    fn written(self, statements: &mut impl Execute) -> Result<Self::Done, Self::Failure>;
}

pub trait Fetches: Debug {
    fn fetched(&mut self, sql: Sql, arguments: Vec<Value>) -> Result<Vec<Vec<Value>>, StoreFailure>;

    fn rows<Row: Columns>(&mut self, query: Prepared<Row>) -> Result<Vec<Row>, StoreFailure> {
        let decode = query.decode;
        self.fetched(query.sql, query.arguments)?
            .into_iter()
            .map(|values| decode(&mut Values::from(values)).map_err(StoreFailure::from))
            .collect()
    }
}

pub trait Execute: Fetches {
    fn executed(&mut self, sql: Sql, arguments: Vec<Value>) -> Result<Written, StoreFailure>;

    fn written<B: Batch>(&mut self, batches: impl IntoIterator<Item = B>) -> Result<B::Done, B::Failure>
    where
        Self: Sized,
    {
        let done =
            batches.into_iter().map(|batch| batch.written(self)).collect::<Result<Vec<B::Done>, B::Failure>>()?;
        Ok(B::Done::total(done))
    }
}

#[derive(Debug, Protocol)]
#[protocol(name = "sql")]
pub struct Prepared<Row> {
    sql: Sql,
    arguments: Vec<Value>,
    decode: fn(&mut Values) -> Result<Row, ColumnFailure>,
}

#[derive(Debug)]
pub struct Values(vec::IntoIter<Value>);

impl Prepared<()> {
    #[must_use]
    pub fn written(sql: Sql, arguments: Vec<Value>) -> Prepared<()> {
        Prepared { sql, arguments, decode: |_values| Ok(()) }
    }
}

impl<Row: Columns> Prepared<Row> {
    #[must_use]
    pub fn read(
        sql: Sql,
        arguments: Vec<Value>,
        decode: fn(&mut Values) -> Result<Row, ColumnFailure>,
    ) -> Prepared<Row> {
        Prepared { sql, arguments, decode }
    }
}

impl Batch for Prepared<()> {
    type Failure = StoreFailure;

    type Done = Written;

    fn written(self, statements: &mut impl Execute) -> Result<Written, StoreFailure> {
        statements.executed(self.sql, self.arguments)
    }
}

impl Values {
    pub fn taken(&mut self) -> Result<Value, ColumnFailure> {
        self.0.next().ok_or(ColumnFailure::Absent)
    }
}

impl From<Vec<Value>> for Values {
    fn from(values: Vec<Value>) -> Values {
        Values(values.into_iter())
    }
}
