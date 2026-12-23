use crate::{Columns, Fetches, Prepared, StoreFailure};

pub trait Query {
    type Rows;

    fn rows(self, statements: &mut impl Fetches) -> Result<Self::Rows, StoreFailure>;
}

pub trait Statement {
    type Row;

    fn prepared(&self) -> Prepared<Self::Row>;
}

impl<Asked: Statement<Row: Columns>> Query for Asked {
    type Rows = Vec<Asked::Row>;

    fn rows(self, statements: &mut impl Fetches) -> Result<Vec<Asked::Row>, StoreFailure> {
        statements.rows(self.prepared())
    }
}
