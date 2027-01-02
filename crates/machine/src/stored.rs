use store_ports::{Batch, Query, Written};

use crate::asked::{Refusal, Request};
use crate::state::Answerer;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fetch<Q>(Q);

#[derive(Debug)]
pub struct Commit<B>(B);

impl<Q> Fetch<Q> {
    #[must_use]
    pub fn new(query: Q) -> Fetch<Q> {
        Fetch(query)
    }
}

impl<B> Commit<B> {
    #[must_use]
    pub fn new(batch: B) -> Commit<B> {
        Commit(batch)
    }
}

impl<Q: Query> Request for Fetch<Q> {
    type Answer = Q::Rows;

    fn answer(&self, answers: &impl Answerer) -> Result<Q::Rows, Refusal> {
        answers.fetched(&self.0)
    }
}

impl<B: Batch> Request for Commit<B> {
    type Answer = Written;

    fn answer(&self, answers: &impl Answerer) -> Result<Written, Refusal> {
        answers.committed(&self.0)
    }
}
