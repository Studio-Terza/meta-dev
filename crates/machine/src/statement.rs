use newtype::Newtype;
use newtype_derive::Newtype;
use pipeline::Measure;
use port_derive::Op;
use store_ports::{Argument, Batch, Execute, Fetches, Query, StoreFailure, Value, Written};
use timer_ports::Wall;

use crate::asked::{Refusal, Request};
use crate::state::{Answerer, Exhausted};

#[derive(Clone, Debug, PartialEq, Eq, Op)]
pub struct Statement {
    sql: Sql,
    arguments: Vec<Argument>,
}

#[derive(Newtype, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Sql(&'static str);

#[derive(Clone, Debug, PartialEq, Eq, Op)]
pub struct Commit(Vec<Statement>);

#[derive(Debug, Default)]
struct Capture(Vec<Statement>);

impl Statement {
    pub(crate) fn new(sql: Sql, arguments: Vec<Argument>) -> Statement {
        Statement { sql, arguments }
    }
}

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

    fn answer<A: Answerer>(&self, answers: &A, _: &mut Wall) -> Result<Self::Answer, Exhausted> {
        answers.committed(&self.0)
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
        self.0.joining(vec![Statement::new(Sql(sql), arguments)]);
        Ok(Vec::new())
    }
}

impl Execute for Capture {
    fn executed(&mut self, sql: &'static str, arguments: Vec<Argument>) -> Result<Written, StoreFailure> {
        self.0.joining(vec![Statement::new(Sql(sql), arguments)]);
        Ok(Written::new(0))
    }
}
