use std::slice;

use newtype::Newtype;
use newtype_derive::{Deserialize, Newtype};
use pipeline::Measure;
use port_derive::Op;
use store_ports::{Argument, Batch, Execute, Fetches, Query, StoreFailure, Value, Written};
use timer_ports::Wall;

use crate::asked::{Answered, Asked, Refusal, Request};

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
pub(crate) struct Replay<'answers>(slice::Iter<'answers, Answered>);

impl Commit {
    pub fn of<B: Batch>(batch: B) -> Commit {
        let mut capture = Capture::default();
        let _captured = batch.written(&mut capture);
        Commit(capture.0)
    }

    pub fn counted(&self) -> Written {
        Written::new(self.0.len())
    }
}

impl Request for Commit {
    type Answer = Result<Written, Refusal>;

    fn asked(&self, _: Wall) -> Vec<Asked> {
        vec![Asked::Committed(self.0.clone())]
    }

    fn heard(&self, answered: &[Answered], _: Wall) -> Result<Written, Refusal> {
        Answered::heard(answered, |told| if let Answered::Committed(written) = told { Some(*written) } else { None })
    }
}

impl Capture {
    pub(crate) fn asked(self) -> Vec<Asked> {
        self.0.into_iter().map(Asked::Fetched).collect()
    }
}

impl Replay<'_> {
    pub(crate) fn of(answered: &[Answered]) -> Result<Replay<'_>, Refusal> {
        let rows =
            Answered::heard(answered, |told| if let Answered::Rows(_rows) = told { Some(answered) } else { None });
        rows.map(|replayed| Replay(replayed.iter()))
    }
}

impl From<Vec<Statement>> for Commit {
    fn from(statements: Vec<Statement>) -> Commit {
        Commit(statements)
    }
}

impl Query for Statement {
    type Rows = Vec<Vec<Value>>;

    fn rows(self, statements: &mut impl Fetches) -> Result<Vec<Vec<Value>>, StoreFailure> {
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

impl Fetches for Capture {
    fn fetched(&mut self, sql: &'static str, arguments: Vec<Argument>) -> Result<Vec<Vec<Value>>, StoreFailure> {
        self.0.joining(vec![Statement { sql: Sql(sql), arguments }]);
        Ok(Vec::new())
    }
}

impl Execute for Capture {
    fn executed(&mut self, sql: &'static str, arguments: Vec<Argument>) -> Result<Written, StoreFailure> {
        self.0.joining(vec![Statement { sql: Sql(sql), arguments }]);
        Ok(Written::new(0))
    }
}

impl Fetches for Replay<'_> {
    fn fetched(&mut self, _: &'static str, _: Vec<Argument>) -> Result<Vec<Vec<Value>>, StoreFailure> {
        Ok(if let Some(Answered::Rows(rows)) = self.0.next() { rows.clone() } else { Vec::new() })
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
