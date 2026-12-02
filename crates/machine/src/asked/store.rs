use port_core::Op;
use store_ports::{Argument, Batch, Execute, Query, StoreFailure};
use timer_ports::Wall;

pub use store_ports::Value;

use super::{Answered, Asked, Heard, Refusal, Request};

#[derive(Clone, Debug, PartialEq, Eq, Op)]
pub struct Statement {
    sql: &'static str,
    arguments: Vec<Argument>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fetch<Q>(pub Q);

#[derive(Clone, Debug, PartialEq, Eq, Op)]
pub struct Commit(Vec<Statement>);

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(untagged)]
pub(crate) enum Cell {
    Integer(i64),
    Text(String),
}

#[derive(Debug, Default)]
struct Capture(Vec<Statement>);

#[derive(Debug)]
struct Replay(Option<Vec<Vec<Value>>>);

impl Statement {
    #[must_use]
    pub fn sql(&self) -> &'static str {
        self.sql
    }

    #[must_use]
    pub fn arguments(&self) -> &[Argument] {
        &self.arguments
    }
}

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

impl From<Vec<Statement>> for Commit {
    fn from(statements: Vec<Statement>) -> Commit {
        Commit(statements)
    }
}

impl<Q: Query + Clone> Request for Fetch<Q> {
    type Answer = Result<Q::Rows, Refusal>;

    fn asked(&self, _: Wall) -> Asked {
        let mut capture = Capture::default();
        let _captured = self.0.clone().rows(&mut capture);
        Asked::Fetched(capture.0.into_iter().next().unwrap_or(Statement { sql: "", arguments: Vec::new() }))
    }

    fn heard(&self, answered: &Answered, _: Wall) -> Result<Q::Rows, Refusal> {
        let Heard::Rows(rows) = answered.heard() else { return Err(Refusal::Unrecorded) };
        self.0.clone().rows(&mut Replay(Some(rows.clone()?))).map_err(Refusal::said)
    }
}

impl Request for Commit {
    type Answer = Result<store_ports::Written, Refusal>;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Committed(self.0.clone())
    }

    fn heard(&self, answered: &Answered, _: Wall) -> Result<store_ports::Written, Refusal> {
        let Heard::Committed(written) = answered.heard() else { return Err(Refusal::Unrecorded) };
        written.clone()
    }
}

impl Query for Statement {
    type Rows = Vec<Vec<Value>>;

    fn rows(self, statements: &mut impl Execute) -> Result<Vec<Vec<Value>>, StoreFailure> {
        statements.fetched(self.sql, self.arguments)
    }
}

impl Batch for Commit {
    type Failure = StoreFailure;

    type Done = store_ports::Written;

    fn written(self, statements: &mut impl Execute) -> Result<store_ports::Written, StoreFailure> {
        let done = self.0.into_iter().map(|statement| statements.executed(statement.sql, statement.arguments));
        Ok(<store_ports::Written as pipeline::Measure>::total(done.collect::<Result<Vec<_>, StoreFailure>>()?))
    }
}

impl Execute for Capture {
    fn fetched(&mut self, sql: &'static str, arguments: Vec<Argument>) -> Result<Vec<Vec<Value>>, StoreFailure> {
        self.0.push(Statement { sql, arguments });
        Ok(Vec::new())
    }

    fn executed(&mut self, sql: &'static str, arguments: Vec<Argument>) -> Result<store_ports::Written, StoreFailure> {
        self.0.push(Statement { sql, arguments });
        Ok(store_ports::Written::new(0))
    }
}

impl Execute for Replay {
    fn fetched(&mut self, _: &'static str, _: Vec<Argument>) -> Result<Vec<Vec<Value>>, StoreFailure> {
        Ok(self.0.take().unwrap_or_default())
    }

    fn executed(&mut self, _: &'static str, _: Vec<Argument>) -> Result<store_ports::Written, StoreFailure> {
        Ok(store_ports::Written::new(0))
    }
}

impl From<Cell> for Value {
    fn from(cell: Cell) -> Value {
        match cell {
            Cell::Integer(integer) => Value::Integer(integer),
            Cell::Text(text) => Value::Text(text),
        }
    }
}
