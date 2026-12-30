use newtype::Newtype;
use store_ports::{Argument, Cause, Fetches, Query, StoreFailure, Value};
use timer_ports::Wall;

use crate::asked::{Refusal, Request};
use crate::state::{Answerer, Exhausted};
use crate::statement::{Sql, Statement};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fetch<Q>(Q);

#[derive(Debug)]
struct Fetching<'answers, A> {
    answers: &'answers A,
    stopped: Option<Stopped>,
}

#[derive(Debug)]
enum Stopped {
    Refused(Refusal),
    Short(Exhausted),
}

impl<Q> Fetch<Q> {
    #[must_use]
    pub fn new(query: Q) -> Fetch<Q> {
        Fetch(query)
    }
}

impl<Q: Query + Clone> Request for Fetch<Q> {
    type Answer = Result<Q::Rows, Refusal>;

    fn answer<A: Answerer>(&self, answers: &A, _: &mut Wall) -> Result<Self::Answer, Exhausted> {
        let mut fetching = Fetching { answers, stopped: None };
        let rows = self.0.clone().rows(&mut fetching);
        match fetching.stopped {
            Some(Stopped::Short(exhausted)) => Err(exhausted),
            Some(Stopped::Refused(refusal)) => Ok(Err(refusal)),
            None => Ok(rows.map_err(Refusal::from)),
        }
    }
}

impl<A: Answerer> Fetches for Fetching<'_, A> {
    fn fetched(&mut self, sql: &'static str, arguments: Vec<Argument>) -> Result<Vec<Vec<Value>>, StoreFailure> {
        let stopped = match self.answers.fetched(&Statement::new(Sql::new(sql), arguments)) {
            Ok(Ok(rows)) => return Ok(rows),
            Ok(Err(refusal)) => Stopped::Refused(refusal),
            Err(exhausted) => Stopped::Short(exhausted),
        };
        self.stopped = Some(stopped);
        Err(StoreFailure::Statement(Cause::told(&Exhausted)))
    }
}
