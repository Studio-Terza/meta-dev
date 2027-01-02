use crate::{ColumnFailure, Fetches, Prepared, StoreFailure};

pub trait Query {
    type Rows;

    fn rows(&self, statements: &mut impl Fetches) -> Result<Self::Rows, StoreFailure>;
}

pub trait Statement {
    type Row;

    fn prepared(&self) -> Result<Prepared<Self::Row>, ColumnFailure>;
}
