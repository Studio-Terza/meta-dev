use std::fmt::Debug;

use crate::{Argument, Batch, Sql, StoreFailure, Value, Written};

pub trait Store: Debug {
    fn fetched(&self, sql: Sql, arguments: Vec<Argument>) -> Result<Vec<Vec<Value>>, StoreFailure>;

    fn written<B: Batch>(&self, batch: B) -> Result<Written, B::Failure>;
}
