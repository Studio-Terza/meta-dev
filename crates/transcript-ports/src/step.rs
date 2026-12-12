use json_derive::Ours;
use newtype::Checked;
use newtype_derive::{CheckedDeserialize, Deserialize, Newtype, Serialize, Spelled};

use crate::{Body, Instant, SessionId, Uuid};

#[derive(Newtype, Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MessageId(String);

#[derive(Newtype, Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ToolUseId(String);

#[derive(Newtype, Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModelName(String);

#[derive(Newtype, Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ToolName(String);

#[derive(Newtype, Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WorkingDirectory(String);

#[derive(Newtype, Serialize, CheckedDeserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[newtype(checked)]
pub struct Tokens(i64);

#[derive(Debug, thiserror::Error)]
#[error("a count of tokens is never negative, not {0}")]
pub struct Overdrawn(i64);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Spend {
    Fresh,
    Written,
    Read,
    Output,
}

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
    #[must_use]
    pub fn spent(&self, spend: Spend) -> Tokens {
        match spend {
            Spend::Fresh => self.fresh,
            Spend::Written => self.written,
            Spend::Read => self.read,
            Spend::Output => self.output,
        }
    }
}

impl Tool {
    pub(crate) fn new(id: ToolUseId, name: ToolName, target: Option<Body>) -> Tool {
        Tool { id, name, target }
    }

    #[must_use]
    pub fn id(&self) -> &ToolUseId {
        &self.id
    }

    #[must_use]
    pub fn name(&self) -> &ToolName {
        &self.name
    }

    #[must_use]
    pub fn target(&self) -> Option<&Body> {
        self.target.as_ref()
    }
}

impl Call {
    #[must_use]
    pub fn message(&self) -> &MessageId {
        &self.message
    }

    #[must_use]
    pub fn session(&self) -> &SessionId {
        &self.session
    }

    #[must_use]
    pub fn at(&self) -> &Instant {
        &self.at
    }

    #[must_use]
    pub fn model(&self) -> &ModelName {
        &self.model
    }

    #[must_use]
    pub fn usage(&self) -> Usage {
        self.usage
    }

    #[must_use]
    pub fn tools(&self) -> &[Tool] {
        &self.tools
    }

    #[must_use]
    pub fn place(&self) -> Option<&WorkingDirectory> {
        self.place.as_ref()
    }
}

impl Opening {
    #[must_use]
    pub fn uuid(&self) -> &Uuid {
        &self.uuid
    }

    #[must_use]
    pub fn session(&self) -> &SessionId {
        &self.session
    }

    #[must_use]
    pub fn at(&self) -> &Instant {
        &self.at
    }

    #[must_use]
    pub fn trigger(&self) -> Trigger {
        self.trigger
    }
}
