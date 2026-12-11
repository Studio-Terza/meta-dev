mod boundary;

use crate::{Authorship, Body, Instant, SessionId, Skipped, Uuid};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Record {
    uuid: Uuid,
    parent: Option<Uuid>,
    session: SessionId,
    at: Instant,
    author: Authorship,
    text: Body,
}

impl Record {
    pub fn made<'held, Held>(
        &'held self,
        built: impl FnOnce(
            &'held Uuid,
            Option<&'held Uuid>,
            &'held SessionId,
            &'held Instant,
            Authorship,
            &'held Body,
        ) -> Held,
    ) -> Held {
        built(&self.uuid, self.parent.as_ref(), &self.session, &self.at, self.author, &self.text)
    }
}

impl Skipped {
    #[must_use]
    pub fn said(&self, session: SessionId, at: Instant, author: Authorship, text: Body) -> Record {
        self.made(|uuid, parent| Record { uuid: uuid.clone(), parent: parent.cloned(), session, at, author, text })
    }
}
