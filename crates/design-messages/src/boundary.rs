pub(crate) mod ignored;

use store_derive::{Columns, Statement};
use store_ports::{Fetches, Statement, StoreFailure};
use transcript_ports::{Authorship, Body, Cursor, Instant, Offset, Record, SessionId, Uuid};

#[derive(Debug, Statement)]
#[statement(
    r#"
INSERT
  OR IGNORE INTO messages (uuid, session, parent, at, author, body)
VALUES
  (?1, ?2, ?3, ?4, ?5, ?6)
"#
)]
pub struct MessageRow {
    uuid: Uuid,
    session: SessionId,
    parent: Option<Uuid>,
    at: Instant,
    author: Authorship,
    body: Body,
}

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
pub struct CursorRow {
    session: SessionId,
    read_to: Offset,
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

impl From<&Record> for MessageRow {
    fn from(record: &Record) -> MessageRow {
        record.made(|uuid, parent, session, at, author, text| MessageRow {
            uuid: uuid.clone(),
            session: session.clone(),
            parent: parent.cloned(),
            at: at.clone(),
            author,
            body: text.clone(),
        })
    }
}

impl CursorRow {
    pub(crate) fn reached(session: &SessionId, cursor: Cursor) -> CursorRow {
        cursor.at(|read_to| CursorRow { session: session.clone(), read_to })
    }

    pub(crate) fn all(statements: &mut impl Fetches) -> Result<Vec<CursorRow>, StoreFailure> {
        statements.rows(AllCursors.prepared())
    }

    pub(crate) fn session(&self) -> &SessionId {
        &self.session
    }
}

impl From<&CursorRow> for Cursor {
    fn from(row: &CursorRow) -> Cursor {
        Cursor::new(row.read_to)
    }
}

impl MessageRow {
    pub fn made<Held>(&self, built: impl FnOnce(Authorship) -> Held) -> Held {
        built(self.author)
    }
}
