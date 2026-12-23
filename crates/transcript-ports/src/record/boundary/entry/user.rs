use file_ports::Text;
use grammar::Grammar;
use grammar::opening::Harnessed;
use invariants::Ignoring;
use json_ports::{Json, JsonFailure, Lenient, Switch};

use super::classified::Classified;
use super::said::{Block, Said, Spoken};
use super::stamp::{Seat, Stamp};
use super::voice::{Listener, Source};
use crate::step::{Step, Trigger};
use crate::{Body, Ignored, Line};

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

#[derive(Debug, serde::Deserialize)]
struct Spoke {
    origin: Option<Block<Source>>,
    #[serde(rename = "turnOrigin")]
    turn: Option<Lenient<TurnOrigin>>,
    #[serde(rename = "isMeta")]
    meta: Option<Switch>,
    #[serde(rename = "isCompactSummary")]
    compacted: Option<Switch>,
    message: Voiced,
}

#[derive(Debug, serde::Deserialize)]
struct Voiced {
    content: Wording,
}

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
    meta: Switch,
    compacted: Switch,
    content: Wording,
}

impl User {
    pub fn read(line: &Text) -> Result<User, JsonFailure> {
        let spoke: Spoke = Json::read(line)?;
        Ok(User {
            stamp: Json::read(line)?,
            origin: spoke.origin,
            turn: spoke.turn.and_then(|read| read.ignoring(Ignored::NotKnown)),
            meta: spoke.meta.unwrap_or_default(),
            compacted: spoke.compacted.unwrap_or_default(),
            content: spoke.message.content,
        })
    }

    pub fn step(&self) -> Option<Step> {
        let opening = self.content.opening()?;
        let trigger = match (self.compacted, Harnessed::read(&opening), self.turn) {
            (Switch::On, _, _) => Trigger::Compacted,
            (Switch::Off, Some(Harnessed::Continuation), _) => Trigger::Restarted,
            (Switch::Off, Some(Harnessed::HookFeedback), _) => Trigger::HookBlock,
            (Switch::Off, None, Some(TurnOrigin::Sdk)) if self.stamp.seat() == Seat::Root => Trigger::Spawned,
            (Switch::Off, Some(Harnessed::PeerMessage), _)
            | (Switch::Off, None, Some(TurnOrigin::Peer | TurnOrigin::Sdk)) => Trigger::Peer,
            (Switch::Off, None, Some(TurnOrigin::Human)) => Trigger::Owner,
            (Switch::Off, None, Some(TurnOrigin::TaskNotification)) => Trigger::Notification,
            (Switch::Off, None, Some(TurnOrigin::Scheduled)) => Trigger::Tick,
            (Switch::Off, None, Some(TurnOrigin::AutoContinuation)) => Trigger::Continued,
            (Switch::Off, None, Some(TurnOrigin::Other)) => Trigger::Unclassified,
            (Switch::Off, None, None) => self.fallen(),
        };
        Some(Step::Opened(self.stamp.opened(trigger)))
    }

    fn fallen(&self) -> Trigger {
        match (&self.origin, self.meta, self.stamp.seat()) {
            (Some(origin), _, _) => origin.trigger(),
            (None, Switch::On, _) => Trigger::Tick,
            (None, Switch::Off, Seat::Root) => Trigger::Spawned,
            (None, Switch::Off, Seat::Reply) => Trigger::Owner,
        }
    }
}

impl Wording {
    fn opening(&self) -> Option<Text> {
        match self {
            Wording::Typed(text) => Some(text.said(Text::clone)),
            Wording::Blocks(blocks) => {
                let answered = blocks.iter().any(|block| matches!(block, Block::Known(Heard::ToolResult)));
                let first = blocks.iter().find_map(|block| match block {
                    Block::Known(Heard::Text { text }) => Some(text.said(Text::clone)),
                    Block::Known(Heard::ToolResult | Heard::Image) | Block::Unknown(_) => None,
                });
                (!answered).then(|| first.unwrap_or_default())
            }
        }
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
