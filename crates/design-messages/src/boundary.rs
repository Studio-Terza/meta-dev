pub(crate) mod ignored;

use store_derive::Statement;
use transcript_ports::{Authorship, Body, Instant, Record, SessionId, Uuid};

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

impl MessageRow {
    pub fn made<Held>(&self, built: impl FnOnce(Authorship) -> Held) -> Held {
        built(self.author)
    }
}
