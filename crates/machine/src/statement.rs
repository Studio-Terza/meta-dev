use pipeline::Measure;
use store_ports::{Argument, Batch, Execute, Sql, Store, StoreFailure, Value, Written};

use crate::asked::{Refusal, Request};
use crate::state::Answerer;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Statement {
    sql: Sql,
    arguments: Vec<Argument>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Commit(Vec<Statement>);

#[derive(Debug, Default)]
struct Capture(Vec<Statement>);

impl Statement {
    pub(crate) fn new(sql: Sql, arguments: Vec<Argument>) -> Statement {
        Statement { sql, arguments }
    }

    pub(crate) fn fetched(&self, store: &impl Store) -> Result<Vec<Vec<Value>>, StoreFailure> {
        store.fetched(self.sql, self.arguments.clone())
    }
}

impl Commit {
    pub fn of<B: Batch>(batch: B) -> Result<Commit, B::Failure> {
        let mut capture = Capture::default();
        batch.written(&mut capture).map(|_captured| Commit(capture.0))
    }
}

impl Request for Commit {
    type Answer = Written;

    fn answer(&self, answers: &impl Answerer) -> Result<Written, Refusal> {
        answers.committed(&self.0)
    }
}

impl From<Vec<Statement>> for Commit {
    fn from(statements: Vec<Statement>) -> Commit {
        Commit(statements)
    }
}

impl Batch for Commit {
    type Failure = StoreFailure;

    fn written(self, statements: &mut impl Execute) -> Result<Written, StoreFailure> {
        self.0.into_iter().map(|statement| statements.executed(statement.sql, statement.arguments)).sum()
    }
}

impl Execute for Capture {
    fn executed(&mut self, sql: Sql, arguments: Vec<Argument>) -> Result<Written, StoreFailure> {
        self.0.joining(vec![Statement::new(sql, arguments)]);
        Ok(Written::default())
    }
}
