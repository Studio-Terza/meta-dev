use store_ports::{Argument, Fetches, Query, Sql, StoreFailure, Value};

use crate::asked::{Refusal, Request};
use crate::state::Answerer;
use crate::statement::Statement;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fetch<Q>(Q);

#[derive(Debug)]
struct Fetching<'answers, A>(&'answers A);

impl<Q> Fetch<Q> {
    #[must_use]
    pub fn new(query: Q) -> Fetch<Q> {
        Fetch(query)
    }
}

impl<Q: Query + Clone> Request for Fetch<Q> {
    type Answer = Q::Rows;

    fn answer(&self, answers: &impl Answerer) -> Result<Q::Rows, Refusal> {
        Ok(self.0.clone().rows(&mut Fetching(answers))?)
    }
}

impl<A: Answerer> Fetches for Fetching<'_, A> {
    fn fetched(&mut self, sql: Sql, arguments: Vec<Argument>) -> Result<Vec<Vec<Value>>, StoreFailure> {
        self.0.fetched(&Statement::new(sql, arguments))
    }
}
