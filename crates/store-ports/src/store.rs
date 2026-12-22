use port_derive::{Ask, Op};

use crate::store_lock::StoreLock;
use crate::{Batch, Busy, Query, StoreFailure};

#[derive(Op, Ask, Debug)]
#[ask(Answer = Result<Q::Rows, StoreFailure>)]
pub struct Read<Q: Query>(pub Q);

#[derive(Op, Ask, Debug)]
#[ask(Answer = Result<B::Done, B::Failure>)]
pub struct Write<B: Batch>(pub B);

#[derive(Op, Ask, Clone, Copy, Debug)]
#[ask(Answer = Result<StoreLock, Busy>)]
pub struct Lock;
