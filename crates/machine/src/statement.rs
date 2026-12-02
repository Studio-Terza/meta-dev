use std::fmt;

use newtype::{Deserialize, Newtype};
use port_core::Op;
use store_ports::{Argument, Batch, Execute, Query, StoreFailure, Value, Written};

#[derive(Clone, Debug, PartialEq, Eq, Op)]
pub struct Statement {
    sql: Sql,
    arguments: Vec<Argument>,
}

#[derive(Newtype, Clone, Copy, Debug, PartialEq, Eq)]
struct Sql(&'static str);

#[derive(Clone, Debug, PartialEq, Eq, Op)]
pub struct Commit(Vec<Statement>);

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(untagged)]
pub(crate) enum Cell {
    Integer(Whole),
    Text(Spelled),
}

#[derive(Newtype, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Whole(i64);

#[derive(Newtype, Deserialize, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Spelled(String);

#[derive(Debug, Default)]
pub(crate) struct Capture(Vec<Statement>);

#[derive(Debug)]
pub(crate) struct Replay(Option<Vec<Vec<Value>>>);

impl Commit {
    pub fn of<B: Batch>(batch: B) -> Commit {
        let mut capture = Capture::default();
        let _captured = batch.written(&mut capture);
        Commit(capture.0)
    }

    #[must_use]
    pub fn statements(&self) -> &[Statement] {
        &self.0
    }
}

impl Capture {
    pub(crate) fn first(self) -> Statement {
        self.0.into_iter().next().unwrap_or(Statement { sql: Sql(""), arguments: Vec::new() })
    }
}

impl Replay {
    pub(crate) fn new(rows: Vec<Vec<Value>>) -> Replay {
        Replay(Some(rows))
    }
}

impl From<Vec<Statement>> for Commit {
    fn from(statements: Vec<Statement>) -> Commit {
        Commit(statements)
    }
}

impl Query for Statement {
    type Rows = Vec<Vec<Value>>;

    fn rows(self, statements: &mut impl Execute) -> Result<Vec<Vec<Value>>, StoreFailure> {
        statements.fetched(self.sql.0, self.arguments)
    }
}

impl Batch for Commit {
    type Failure = StoreFailure;

    type Done = Written;

    fn written(self, statements: &mut impl Execute) -> Result<Written, StoreFailure> {
        let done = self.0.into_iter().map(|statement| statements.executed(statement.sql.0, statement.arguments));
        Ok(<Written as pipeline::Measure>::total(done.collect::<Result<Vec<Written>, StoreFailure>>()?))
    }
}

impl Execute for Capture {
    fn fetched(&mut self, sql: &'static str, arguments: Vec<Argument>) -> Result<Vec<Vec<Value>>, StoreFailure> {
        self.0.push(Statement { sql: Sql(sql), arguments });
        Ok(Vec::new())
    }

    fn executed(&mut self, sql: &'static str, arguments: Vec<Argument>) -> Result<Written, StoreFailure> {
        self.0.push(Statement { sql: Sql(sql), arguments });
        Ok(Written::new(0))
    }
}

impl Execute for Replay {
    fn fetched(&mut self, _: &'static str, _: Vec<Argument>) -> Result<Vec<Vec<Value>>, StoreFailure> {
        Ok(self.0.take().unwrap_or_default())
    }

    fn executed(&mut self, _: &'static str, _: Vec<Argument>) -> Result<Written, StoreFailure> {
        Ok(Written::new(0))
    }
}

impl From<Cell> for Value {
    fn from(cell: Cell) -> Value {
        match cell {
            Cell::Integer(integer) => Value::Integer(integer.0),
            Cell::Text(text) => Value::Text(text.0),
        }
    }
}

impl fmt::Display for Statement {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let spoken: String = self.sql.0.chars().map(|letter| if letter == '\n' { ' ' } else { letter }).collect();
        write!(formatter, "{spoken}{:?}", self.arguments)
    }
}
