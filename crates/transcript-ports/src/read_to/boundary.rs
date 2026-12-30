use file_ports::{Bytes, Location, Size};
use json_derive::Ours;
use machine::ReadFrom;
use port_derive::Op;
use store_derive::{Columns, Statement};
use store_ports::{Fetches, Prepared, Query, Statement, StoreFailure, Written};

use crate::{Read, SessionId};

#[derive(Clone, Copy, Debug, Op)]
pub struct SessionCursors;

#[derive(Debug, Statement)]
#[statement(
    r#"
SELECT
  session,
  read_to
FROM
  cursors
"#,
    Row = ReadTo
)]
struct AllCursors;

#[derive(Clone, Debug, PartialEq, Eq, Columns, Statement, serde::Serialize, Ours)]
#[serde(into = "Reached")]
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
pub struct ReadTo {
    session: SessionId,
    read_to: Size,
}

#[derive(serde::Serialize)]
struct Reached {
    session: String,
    read_to: String,
}

impl From<ReadTo> for Reached {
    fn from(ReadTo { session, read_to }: ReadTo) -> Reached {
        Reached { session: session.to_string(), read_to: read_to.to_string() }
    }
}

impl From<SessionId> for ReadTo {
    fn from(session: SessionId) -> ReadTo {
        ReadTo { session, read_to: Size::default() }
    }
}

impl ReadTo {
    #[must_use]
    pub fn resumed(self, held: &[ReadTo]) -> ReadTo {
        held.iter().find(|kept| kept.session == self.session).cloned().unwrap_or(self)
    }

    #[must_use]
    pub fn reading(&self, file: Location) -> ReadFrom {
        ReadFrom::new(file, self.read_to)
    }

    #[must_use]
    pub fn complete(&self, bytes: &Bytes) -> Read {
        Read::complete(bytes, self.read_to)
    }

    #[must_use]
    pub fn moved(&self, read_to: Size) -> Option<ReadTo> {
        (self.read_to != read_to).then(|| ReadTo { session: self.session.clone(), read_to })
    }

    #[must_use]
    pub fn filed(&self, read: &Read) -> Vec<Prepared<Written>> {
        read.stepped(&self.session).into_iter().chain([self.prepared()]).collect()
    }
}

impl Query for SessionCursors {
    type Rows = Vec<ReadTo>;

    fn rows(self, statements: &mut impl Fetches) -> Result<Vec<ReadTo>, StoreFailure> {
        statements.rows(AllCursors.prepared())
    }
}
