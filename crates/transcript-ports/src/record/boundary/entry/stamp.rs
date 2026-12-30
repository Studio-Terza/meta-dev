use crate::step::{Call, MessageId, ModelName, Opening, Tool, Trigger, Usage, WorkingDirectory};
use crate::{Authorship, Body, Fed, Instant, Line, Record, SessionId, Skipped, Unrecognised, Uuid};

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rooted {
    First,
    Later,
}

#[derive(Debug)]
struct Main(Stamp);

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
pub(crate) struct Passing {
    uuid: Option<Uuid>,
    #[serde(rename = "parentUuid")]
    parent: Option<Uuid>,
}

impl From<bool> for Chain {
    fn from(side: bool) -> Chain {
        Chain(side.then_some(Side))
    }
}

impl From<Stamp> for Skipped {
    fn from(stamp: Stamp) -> Skipped {
        Skipped::new(stamp.uuid, stamp.parent)
    }
}

impl Stamp {
    pub fn said(self, author: Authorship, text: Body) -> Line {
        match self.chain.0 {
            None => Line::Said(Main(self).voiced(author, text)),
            Some(Side) => Line::Skipped(Skipped::from(self)),
        }
    }

    pub fn fed(self, text: Body) -> Line {
        match self.chain.0 {
            None => {
                let at = self.timestamp.clone();
                Line::Fed(Fed::new(Skipped::from(self), at, text))
            }
            Some(Side) => Line::Skipped(Skipped::from(self)),
        }
    }

    pub fn unrecognised(self, unrecognised: Unrecognised) -> Line {
        Line::Unrecognised(unrecognised.within(self.uuid, self.parent))
    }

    pub fn called(
        &self,
        message: MessageId,
        model: ModelName,
        usage: Usage,
        tools: Vec<Tool>,
        place: Option<WorkingDirectory>,
    ) -> Call {
        Call::new(message, self.session.clone(), self.timestamp.clone(), model, usage, tools, place)
    }

    pub fn opened(&self, trigger: Trigger) -> Opening {
        let delegated = match (self.chain.0, trigger) {
            (Some(Side), Trigger::Spawned) => Trigger::Delegated,
            (Some(Side) | None, other) => other,
        };
        Opening::new(self.uuid.clone(), self.session.clone(), self.timestamp.clone(), delegated)
    }

    pub fn rooted(&self) -> Rooted {
        self.parent.as_ref().map_or(Rooted::First, |_parent| Rooted::Later)
    }
}

impl Main {
    fn voiced(self, author: Authorship, text: Body) -> Record {
        let Main(Stamp { uuid, parent, session, timestamp, .. }) = self;
        Record { uuid, parent, session, at: timestamp, author, text }
    }
}

impl Passing {
    pub fn line(self) -> Option<Line> {
        self.uuid.map(|uuid| Line::Skipped(Skipped::new(uuid, self.parent)))
    }
}
