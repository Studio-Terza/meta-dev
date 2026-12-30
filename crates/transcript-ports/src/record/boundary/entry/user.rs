use json_ports::{Json, JsonFailure, Lenient, Text};

use super::classified::Classified;
use super::harnessed::Harnessed;
use super::said::{Block, Said, Spoken};
use super::stamp::{Rooted, Stamp};
use super::voice::{Listener, Source};
use crate::step::{Step, Trigger};
use crate::{Body, Line};

#[derive(Debug, serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Heard {
    Text { text: Body },
    ToolResult,
    Image,
}

#[derive(Debug, serde::Deserialize)]
#[serde(untagged)]
pub enum Wording {
    Typed(Body),
    Blocks(Vec<Block<Heard>>),
}

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
struct Spoke {
    origin: Option<Block<Source>>,
    #[serde(default, rename = "turnOrigin", deserialize_with = "Lenient::known")]
    turn: Option<TurnOrigin>,
    #[serde(rename = "isMeta")]
    meta: Option<Meta>,
    #[serde(rename = "isCompactSummary")]
    compacted: Option<Compacted>,
    message: Voiced,
}

#[derive(Debug, serde::Deserialize)]
struct Voiced {
    content: Wording,
}

#[derive(Clone, Copy, Debug)]
struct Injected;

#[derive(Clone, Copy, Debug, Default, serde::Deserialize)]
#[serde(from = "bool")]
struct Meta(Option<Injected>);

#[derive(Clone, Copy, Debug, Default, serde::Deserialize)]
#[serde(from = "bool")]
struct Compacted(Option<Injected>);

#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
enum TurnOrigin {
    Human,
    Sdk,
    TaskNotification,
    Peer,
    Scheduled,
    AutoContinuation,
    #[serde(other)]
    Other,
}

#[derive(Debug)]
pub(crate) struct User {
    stamp: Stamp,
    origin: Option<Block<Source>>,
    turn: Option<TurnOrigin>,
    meta: Meta,
    compacted: Compacted,
    content: Wording,
}

impl User {
    pub fn read(line: &Text) -> Result<User, JsonFailure> {
        let spoke = line.decoded::<Json, Spoke>()?;
        Ok(User {
            stamp: line.decoded::<Json, _>()?,
            origin: spoke.origin,
            turn: spoke.turn,
            meta: spoke.meta.unwrap_or_default(),
            compacted: spoke.compacted.unwrap_or_default(),
            content: spoke.message.content,
        })
    }

    pub fn step(&self) -> Option<Step> {
        let harnessed = self.content.unanswered()?.harnessed();
        let rooted = self.stamp.rooted() == Rooted::First;
        let trigger = match (self.compacted.0, harnessed, self.turn) {
            (Some(Injected), _, _) => Trigger::Compacted,
            (None, Some(Harnessed::Continuation), _) => Trigger::Restarted,
            (None, Some(Harnessed::HookFeedback), _) => Trigger::HookBlock,
            (None, None, Some(TurnOrigin::Sdk)) if rooted => Trigger::Spawned,
            (None, Some(Harnessed::PeerMessage), _) | (None, None, Some(TurnOrigin::Peer | TurnOrigin::Sdk)) => {
                Trigger::Peer
            }
            (None, None, Some(TurnOrigin::Human)) => Trigger::Owner,
            (None, None, Some(TurnOrigin::TaskNotification)) => Trigger::Notification,
            (None, None, Some(TurnOrigin::Scheduled)) => Trigger::Tick,
            (None, None, Some(TurnOrigin::AutoContinuation)) => Trigger::Continued,
            (None, None, Some(TurnOrigin::Other)) => Trigger::Unclassified,
            (None, None, None) => self.fallen(),
        };
        Some(Step::Opened(self.stamp.opened(trigger)))
    }

    fn fallen(&self) -> Trigger {
        match (&self.origin, self.meta.0, self.stamp.rooted()) {
            (Some(origin), _, _) => origin.trigger(),
            (None, Some(Injected), _) => Trigger::Tick,
            (None, None, Rooted::First) => Trigger::Spawned,
            (None, None, Rooted::Later) => Trigger::Owner,
        }
    }
}

impl From<bool> for Meta {
    fn from(injected: bool) -> Meta {
        Meta(injected.then_some(Injected))
    }
}

impl From<bool> for Compacted {
    fn from(compacted: bool) -> Compacted {
        Compacted(compacted.then_some(Injected))
    }
}

impl Wording {
    fn unanswered(&self) -> Option<&Wording> {
        let blocks = match self {
            Wording::Typed(_) => &Vec::new(),
            Wording::Blocks(blocks) => blocks,
        };
        let answered = blocks.iter().any(|block| matches!(block, Block::Known(Heard::ToolResult)));
        (!answered).then_some(self)
    }

    fn harnessed(&self) -> Option<Harnessed> {
        let first = match self {
            Wording::Typed(text) => Some(text),
            Wording::Blocks(blocks) => blocks.iter().find_map(|block| match block {
                Block::Known(Heard::Text { text }) => Some(text),
                Block::Known(Heard::ToolResult | Heard::Image) | Block::Unknown(_) => None,
            }),
        };
        first.and_then(Body::read)
    }
}

impl Spoken for Heard {
    fn said(self) -> Said {
        match self {
            Heard::Text { text } => Said::Text(text),
            Heard::ToolResult | Heard::Image => Said::Silent,
        }
    }
}

impl From<Wording> for Said {
    fn from(content: Wording) -> Said {
        match content {
            Wording::Typed(text) => Said::Text(text),
            Wording::Blocks(blocks) => blocks.into_iter().map(Said::from).collect(),
        }
    }
}

impl Classified for User {
    fn line(self) -> Line {
        Said::from(self.content).heard(Listener::new(self.stamp, self.origin))
    }
}
