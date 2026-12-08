use port_core::Op;

use crate::{Fetches, Prepared, StoreFailure};

pub trait Query: Op {
    type Rows;

    fn rows(self, statements: &mut impl Fetches) -> Result<Self::Rows, StoreFailure>;
}

pub trait Statement {
    type Row;

    fn prepared(&self) -> Prepared<Self::Row>;
}
