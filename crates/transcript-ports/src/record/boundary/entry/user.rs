use grammar::Grammar;
use grammar::opening::Harnessed;
use invariants::Ignoring;
use json_ports::{JsonFailure, Object};

use super::classified::Classified;
use super::said::{Block, Recognised, Said, Spoken};
use super::stamp::Stamp;
use super::voice::{Listener, Source};
use crate::step::{Step, Trigger};
use crate::{Body, Ignored, Line};

#[derive(Debug)]
pub enum Heard {
    Text { text: Body },
    ToolResult,
    Image,
}

#[derive(strum::EnumString, Clone, Copy, Debug)]
#[strum(serialize_all = "snake_case")]
enum Tag {
    Text,
    ToolResult,
    Image,
}

#[derive(Debug)]
pub enum Wording {
    Typed(Body),
    Blocks(Vec<Block<Heard>>),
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
    const ORIGIN: &'static str = "origin";
    const TURN: &'static str = "turnOrigin";
    const META: &'static str = "isMeta";
    const COMPACTED: &'static str = "isCompactSummary";
    const MESSAGE: &'static str = "message";
    const CONTENT: &'static str = "content";

    pub fn read(entry: Object<'_>) -> Result<User, JsonFailure> {
        let origin = entry.present(Self::ORIGIN).map(Block::read).transpose()?;
        let turn = entry.field(Self::TURN).ignoring(Ignored::NotKnown);
        let meta = entry.present(Self::META).map_or_else(|| Ok(Meta::default()), Object::whole)?;
        let compacted = entry.present(Self::COMPACTED).map_or_else(|| Ok(Compacted::default()), Object::whole)?;
        let content = Wording::read(entry.required(Self::MESSAGE)?.required(Self::CONTENT)?)?;
        Ok(User { stamp: entry.whole()?, origin, turn, meta, compacted, content })
    }

    pub fn step(&self) -> Option<Step> {
        let opening = self.content.opening()?;
        let rooted = self.stamp.parent().is_none();
        let trigger = match (self.compacted.0, Harnessed::read(opening), self.turn) {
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
        match (&self.origin, self.meta.0, self.stamp.parent()) {
            (Some(origin), _, _) => origin.trigger(),
            (None, Some(Injected), _) => Trigger::Tick,
            (None, None, None) => Trigger::Spawned,
            (None, None, Some(_)) => Trigger::Owner,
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
    fn opening(&self) -> Option<&str> {
        match self {
            Wording::Typed(text) => Some(text.read()),
            Wording::Blocks(blocks) => {
                let answered = blocks.iter().any(|block| matches!(block, Block::Known(Heard::ToolResult)));
                let first = blocks.iter().find_map(|block| match block {
                    Block::Known(Heard::Text { text }) => Some(text.read()),
                    Block::Known(Heard::ToolResult | Heard::Image) | Block::Unknown(_) => None,
                });
                (!answered).then(|| first.unwrap_or_default())
            }
        }
    }

    pub fn read(content: Object<'_>) -> Result<Wording, JsonFailure> {
        content.whole().ignoring(Ignored::NotKnown).map_or_else(
            || content.each()?.into_iter().map(Block::read).collect::<Result<_, _>>().map(Wording::Blocks),
            |typed| Ok(Wording::Typed(typed)),
        )
    }
}

impl Heard {
    const TEXT: &'static str = "text";
}

impl Recognised for Heard {
    fn recognised(block: Object<'_>) -> Option<Heard> {
        let tag: Tag = block.tag(Object::TYPE)?.parse().ignoring(Ignored::NotKnown)?;
        match tag {
            Tag::Text => block.field(Self::TEXT).ignoring(Ignored::NotKnown).map(|text| Heard::Text { text }),
            Tag::ToolResult => Some(Heard::ToolResult),
            Tag::Image => Some(Heard::Image),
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
