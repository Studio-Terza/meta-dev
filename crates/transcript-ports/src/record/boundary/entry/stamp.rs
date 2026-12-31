use crate::{Authorship, Body, Fed, Instant, Line, Record, SessionId, Uuid};

#[derive(Clone, Copy, Debug)]
struct Side;

#[derive(Clone, Copy, Debug, Default, serde::Deserialize)]
#[serde(from = "bool")]
struct Chain(Option<Side>);

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
pub(crate) struct Stamp {
    uuid: Uuid,
    #[serde(rename = "parentUuid")]
    parent: Option<Uuid>,
    #[serde(rename = "sessionId")]
    session: SessionId,
    timestamp: Instant,
    #[serde(rename = "isSidechain", default)]
    chain: Chain,
}

#[derive(Debug)]
struct Main(Stamp);

impl From<bool> for Chain {
    fn from(side: bool) -> Chain {
        Chain(side.then_some(Side))
    }
}

impl Stamp {
    pub fn said(self, author: Authorship, text: Body) -> Option<Line> {
        match self.chain.0 {
            None => Some(Line::Said(Main(self).voiced(author, text))),
            Some(Side) => None,
        }
    }

    pub fn fed(self, text: Body) -> Option<Line> {
        match self.chain.0 {
            None => Some(Line::Fed(Fed::new(self.timestamp, text))),
            Some(Side) => None,
        }
    }
}

impl Main {
    fn voiced(self, author: Authorship, text: Body) -> Record {
        let Main(Stamp { uuid, parent, session, timestamp, .. }) = self;
        Record { uuid, parent, session, at: timestamp, author, text }
    }
}
