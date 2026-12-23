use std::collections::BTreeMap;

use store_derive::{Columns, Statement};
use store_ports::{Fetches, Query, Statement, StoreFailure};
use transcript_ports::{Cursor, SessionId};

#[derive(Clone, Copy, Debug)]
pub struct SessionCursors;

#[derive(Debug, Default)]
pub struct Cursors(BTreeMap<SessionId, Cursor>);

#[derive(Clone, Debug, PartialEq, Eq, Columns, Statement)]
#[statement(
    r#"
INSERT INTO
  cursors (session, read_to)
VALUES
  (?1, ?2)
ON CONFLICT (session) DO UPDATE
SET
  read_to = excluded.read_to
WHERE
  read_to != excluded.read_to
"#
)]
pub(crate) struct CursorRow {
    pub session: SessionId,
    pub read_to: Cursor,
}

#[derive(Debug, Statement)]
#[statement(
    r#"
SELECT
  session,
  read_to
FROM
  cursors
"#,
    Row = CursorRow
)]
struct AllCursors;

impl Cursors {
    #[must_use]
    pub fn resuming(&self, session: &SessionId) -> Cursor {
        self.0.get(session).copied().unwrap_or_default()
    }
}

impl Query for SessionCursors {
    type Rows = Cursors;

    fn rows(self, statements: &mut impl Fetches) -> Result<Cursors, StoreFailure> {
        let rows = statements.rows(AllCursors.prepared())?;
        Ok(Cursors(rows.into_iter().map(|row| (row.session, row.read_to)).collect()))
    }
}
