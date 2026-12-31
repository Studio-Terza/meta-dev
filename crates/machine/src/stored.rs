use store_ports::{Argument, Cause, Fetches, Query, Sql, StoreFailure, Value};

use crate::asked::{Refusal, Request};
use crate::state::Answerer;
use crate::statement::Statement;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fetch<Q>(Q);

#[derive(Debug)]
struct Fetching<'answers, A> {
    answers: &'answers A,
    refused: Option<Refusal>,
}

impl<Q> Fetch<Q> {
    #[must_use]
    pub fn new(query: Q) -> Fetch<Q> {
        Fetch(query)
    }
}

impl<Q: Query + Clone> Request for Fetch<Q> {
    type Answer = Result<Q::Rows, Refusal>;

    fn answer(&self, answers: &impl Answerer) -> Self::Answer {
        let mut fetching = Fetching { answers, refused: None };
        let rows = self.0.clone().rows(&mut fetching);
        fetching.refused.map_or_else(|| rows.map_err(Refusal::from), Err)
    }
}

impl<A: Answerer> Fetches for Fetching<'_, A> {
    fn fetched(&mut self, sql: Sql, arguments: Vec<Argument>) -> Result<Vec<Vec<Value>>, StoreFailure> {
        self.answers.fetched(&Statement::new(sql, arguments)).map_err(|refusal| {
            let failure = StoreFailure::Statement(Cause::told(&refusal));
            self.refused = Some(refusal);
            failure
        })
    }
}
