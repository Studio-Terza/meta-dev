use port_core::Op;

use crate::{Fetches, StoreFailure};

pub trait Query: Op {
    type Rows;

    fn rows(self, statements: &mut impl Fetches) -> Result<Self::Rows, StoreFailure>;
}
