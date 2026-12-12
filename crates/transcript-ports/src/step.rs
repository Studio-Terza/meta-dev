use file_ports::Location;
use newtype::{Checked, CheckedDeserialize, Deserialize, Display, Newtype, Ours, Serialize, Spelled};

use crate::{Body, Instant, SessionId, Uuid};

#[derive(Newtype, Display, Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MessageId(String);

#[derive(Newtype, Display, Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ToolUseId(String);

#[derive(Newtype, Display, Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModelName(String);

#[derive(Newtype, Display, Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ToolName(String);

#[derive(Newtype, Display, Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WorkingDirectory(String);

#[derive(
    Newtype, Display, Serialize, CheckedDeserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
#[newtype(checked)]
pub struct Tokens(i64);

#[derive(Debug, thiserror::Error)]
#[error("a count of tokens is never negative, not {0}")]
pub struct Overdrawn(i64);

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
    strum::EnumString,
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

impl Checked for Tokens {
    type Error = Overdrawn;

    fn checked(inner: &i64) -> Result<&i64, Overdrawn> {
        u64::try_from(*inner).map(|_unsigned| inner).map_err(|_signed| Overdrawn(*inner))
    }
}

impl Usage {
    pub fn made<Held>(&self, built: impl FnOnce(Tokens, Tokens, Tokens, Tokens) -> Held) -> Held {
        built(self.fresh, self.written, self.read, self.output)
    }
}

impl Tokens {
    pub fn counted<Held>(self, built: impl FnOnce(i64) -> Held) -> Held {
        built(self.0)
    }
}

impl ModelName {
    #[must_use]
    pub fn family(&self, named: &str) -> Option<&ModelName> {
        self.0.contains(named).then_some(self)
    }
}

impl ToolName {
    pub fn named<'held, Held>(&'held self, built: impl FnOnce(&'held str) -> Held) -> Held {
        built(&self.0)
    }
}

impl WorkingDirectory {
    #[must_use]
    pub fn located(&self) -> Location {
        Location::from(self.0.as_str())
    }
}

impl Tool {
    pub(crate) fn new(id: ToolUseId, name: ToolName, target: Option<Body>) -> Tool {
        Tool { id, name, target }
    }

    pub fn made<Held>(&self, built: impl FnOnce(&ToolUseId, &ToolName, Option<&Body>) -> Held) -> Held {
        built(&self.id, &self.name, self.target.as_ref())
    }
}

impl Call {
    pub fn made<Held>(
        &self,
        built: impl FnOnce(&MessageId, &SessionId, &Instant, &ModelName, Usage, Option<&WorkingDirectory>) -> Held,
    ) -> Held {
        built(&self.message, &self.session, &self.at, &self.model, self.usage, self.place.as_ref())
    }

    #[must_use]
    pub fn tools(&self) -> &[Tool] {
        &self.tools
    }
}

impl Opening {
    pub fn made<Held>(&self, built: impl FnOnce(&Uuid, &SessionId, &Instant, Trigger) -> Held) -> Held {
        built(&self.uuid, &self.session, &self.at, self.trigger)
    }
}
