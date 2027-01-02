use std::fmt::Debug;

use crate::{Batch, Query, StoreFailure, Written};

pub trait Store: Debug {
    fn fetched<Q: Query>(&self, query: &Q) -> Result<Q::Rows, StoreFailure>;

    fn written<B: Batch>(&self, batch: &B) -> Result<Written, StoreFailure>;
}
