use port_derive::Ask;

use crate::{Batch, Query, StoreFailure};

#[derive(Ask, Debug)]
#[ask(Answer = Result<Q::Rows, StoreFailure>)]
pub struct Read<Q: Query>(pub Q);

#[derive(Ask, Debug)]
#[ask(Answer = Result<B::Done, B::Failure>)]
pub struct Write<B: Batch>(pub B);
