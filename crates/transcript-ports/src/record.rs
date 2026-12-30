mod boundary;

use std::fmt;

use store_derive::Statement;

use crate::{Authorship, Body, Instant, SessionId, Uuid};

pub(crate) use boundary::Parsed;

#[derive(Clone, Debug, PartialEq, Eq, Statement)]
#[statement(
    r#"
INSERT
  OR IGNORE INTO messages (uuid, session, parent, at, author, body)
VALUES
  (?1, ?2, ?3, ?4, ?5, ?6)
"#
)]
pub struct Record {
    uuid: Uuid,
    session: SessionId,
    parent: Option<Uuid>,
    at: Instant,
    author: Authorship,
    text: Body,
}

impl Record {
    #[must_use]
    pub fn by(&self, author: Authorship) -> Option<&Record> {
        (self.author == author).then_some(self)
    }
}

impl fmt::Display for Record {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.text.fmt(formatter)
    }
}
