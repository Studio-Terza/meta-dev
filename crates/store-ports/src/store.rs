use port_core::Op;
use port_derive::{Ask, Op};

use crate::store_lock::StoreLock;
use crate::{Batch, Busy, Execute, Fetches, Query, StoreFailure};

#[derive(Ask, Debug)]
#[ask(Answer = Result<Q::Rows, StoreFailure>)]
pub struct Read<Q: Query>(Q);

#[derive(Ask, Debug)]
#[ask(Answer = Result<B::Done, B::Failure>)]
pub struct Write<B: Batch>(B);

#[derive(Op, Ask, Clone, Copy, Debug)]
#[ask(Answer = Result<StoreLock, Busy>)]
pub struct Lock;

impl<Q: Query> Op for Read<Q> {
    const NAME: &'static str = Q::NAME;
}

impl<Q: Query> Query for Read<Q> {
    type Rows = Q::Rows;

    fn rows(self, statements: &mut impl Fetches) -> Result<Q::Rows, StoreFailure> {
        self.0.rows(statements)
    }
}

impl<Q: Query> Read<Q> {
    #[must_use]
    pub fn new(query: Q) -> Read<Q> {
        Read(query)
    }
}

impl<B: Batch> Op for Write<B> {
    const NAME: &'static str = B::NAME;
}

impl<B: Batch> Batch for Write<B> {
    type Failure = B::Failure;

    type Done = B::Done;

    fn written(self, statements: &mut impl Execute) -> Result<B::Done, B::Failure> {
        self.0.written(statements)
    }
}

impl<B: Batch> Write<B> {
    #[must_use]
    pub fn new(batch: B) -> Write<B> {
        Write(batch)
    }
}
