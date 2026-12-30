mod stored;

use file_ports::Location;
use grammar::{Grammar, Spelt};
use json_derive::Ours;
use newtype_derive::{Deserialize, Display, Newtype, Serialize};
use store_derive::{Column, Spelled};

use crate::{Body, Instant, SessionId, Uuid};

#[derive(Newtype, Column, Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MessageId(String);

#[derive(Newtype, Column, Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ToolUseId(String);

#[derive(Newtype, Display, Column, Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModelName(String);

#[derive(Newtype, Display, Column, Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ToolName(String);

#[derive(Newtype, Display, Column, Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WorkingDirectory(String);

#[derive(
    Newtype, Column, Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub struct Tokens(u32);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize, Ours)]
pub struct Usage {
    #[serde(rename = "input_tokens", default)]
    fresh: Tokens,
    #[serde(rename = "cache_creation_input_tokens", default)]
    written: Tokens,
    #[serde(rename = "cache_read_input_tokens", default)]
    read: Tokens,
    #[serde(rename = "output_tokens", default)]
    output: Tokens,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, Ours)]
pub struct Tool {
    id: ToolUseId,
    name: ToolName,
    target: Option<Body>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, Ours)]
pub struct Call {
    message: MessageId,
    session: SessionId,
    at: Instant,
    model: ModelName,
    usage: Usage,
    tools: Vec<Tool>,
    place: Option<WorkingDirectory>,
}

#[derive(
    Spelled,
    strum::Display,
    strum::VariantArray,
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
    serde::Serialize,
    Ours,
)]
#[strum(serialize_all = "snake_case")]
#[serde(rename_all = "snake_case")]
pub enum Trigger {
    Owner,
    HookBlock,
    Notification,
    Tick,
    Peer,
    Spawned,
    Delegated,
    Forked,
    Continued,
    Compacted,
    Restarted,
    Unclassified,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, Ours)]
pub struct Opening {
    uuid: Uuid,
    session: SessionId,
    at: Instant,
    trigger: Trigger,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, Ours)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Opened(Opening),
    Called(Call),
}

impl ToolName {
    #[must_use]
    pub fn read<Held: Grammar>(&self) -> Option<Held> {
        Held::spelled(&self.0)
    }
}

impl From<&WorkingDirectory> for Location {
    fn from(place: &WorkingDirectory) -> Location {
        Location::from(place.0.as_str())
    }
}

impl Call {
    pub(crate) fn new(
        message: MessageId,
        session: SessionId,
        at: Instant,
        model: ModelName,
        usage: Usage,
        tools: Vec<Tool>,
        place: Option<WorkingDirectory>,
    ) -> Call {
        Call { message, session, at, model, usage, tools, place }
    }
}

impl Opening {
    pub(crate) fn new(uuid: Uuid, session: SessionId, at: Instant, trigger: Trigger) -> Opening {
        Opening { uuid, session, at, trigger }
    }
}

impl Tool {
    pub(crate) fn new(id: ToolUseId, name: ToolName, target: Option<Body>) -> Tool {
        Tool { id, name, target }
    }
}
