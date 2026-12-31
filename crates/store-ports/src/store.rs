use std::fmt::Debug;

use crate::{Batch, Query, StoreFailure};

pub trait Store: Debug {
    fn read<Q: Query>(&self, query: Q) -> Result<Q::Rows, StoreFailure>;

    fn written<B: Batch>(&self, batch: B) -> Result<B::Done, B::Failure>;
}
