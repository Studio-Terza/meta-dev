use std::fmt::Debug;
use std::vec;

use newtype_derive::{Display, Newtype};
use pipeline::Measure;
use port_core::Op;
use port_derive::{Op, Protocol};

use crate::{Argument, ColumnFailure, Columns, FromValue, StoreFailure, Value, Written};

pub trait Batch: Op {
    type Failure: From<StoreFailure>;

    type Done: Measure;

    fn written(self, statements: &mut impl Execute) -> Result<Self::Done, Self::Failure>;
}

pub trait Fetches: Debug {
    fn fetched(&mut self, sql: Sql, arguments: Vec<Argument>) -> Result<Vec<Vec<Value>>, StoreFailure>;

    fn rows<Row: Columns>(&mut self, query: Prepared<Row>) -> Result<Vec<Row>, StoreFailure> {
        let decode = query.decode;
        self.fetched(query.sql, query.arguments)?
            .into_iter()
            .map(|values| decode(&mut Values::from(values)).map_err(StoreFailure::from))
            .collect()
    }
}

pub trait Execute: Fetches {
    fn executed(&mut self, sql: Sql, arguments: Vec<Argument>) -> Result<Written, StoreFailure>;

    fn written<B: Batch>(&mut self, batches: impl IntoIterator<Item = B>) -> Result<B::Done, B::Failure>
    where
        Self: Sized,
    {
        let done =
            batches.into_iter().map(|batch| batch.written(self)).collect::<Result<Vec<B::Done>, B::Failure>>()?;
        Ok(B::Done::total(done))
    }
}

#[derive(Newtype, Display, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Sql(&'static str);

#[derive(Debug, Op, Protocol)]
#[protocol(name = "sql")]
pub struct Prepared<Row> {
    sql: Sql,
    arguments: Vec<Argument>,
    decode: fn(&mut Values) -> Result<Row, ColumnFailure>,
}

#[derive(Debug)]
pub struct Values(vec::IntoIter<Value>);

impl Prepared<Written> {
    #[must_use]
    pub fn written(sql: &'static str, arguments: Vec<Argument>) -> Prepared<Written> {
        Prepared { sql: Sql(sql), arguments, decode: |_values| Err(ColumnFailure::Absent) }
    }
}

impl<Row: Columns> Prepared<Row> {
    #[must_use]
    pub fn read(
        sql: &'static str,
        arguments: Vec<Argument>,
        decode: fn(&mut Values) -> Result<Row, ColumnFailure>,
    ) -> Prepared<Row> {
        Prepared { sql: Sql(sql), arguments, decode }
    }
}

impl Batch for Prepared<Written> {
    type Failure = StoreFailure;

    type Done = Written;

    fn written(self, statements: &mut impl Execute) -> Result<Written, StoreFailure> {
        statements.executed(self.sql, self.arguments)
    }
}

impl Values {
    pub fn taken<Column: FromValue>(&mut self) -> Result<Column, ColumnFailure> {
        self.0.next().ok_or(ColumnFailure::Absent).and_then(Value::read)
    }
}

impl From<Vec<Value>> for Values {
    fn from(values: Vec<Value>) -> Values {
        Values(values.into_iter())
    }
}
