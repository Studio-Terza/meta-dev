use store_ports::{Fetches, Query, StoreFailure};

use super::SessionCursors;
use crate::Cursors;
use crate::boundary::CursorRow;

impl Query for SessionCursors {
    type Rows = Cursors;

    fn rows(self, statements: &mut impl Fetches) -> Result<Cursors, StoreFailure> {
        CursorRow::all(statements).map(|rows| Cursors::resumed(&rows))
    }
}
