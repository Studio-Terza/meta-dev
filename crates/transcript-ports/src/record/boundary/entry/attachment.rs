use file_ports::Text;
use invariants::Ignoring;
use json_ports::{Json, JsonFailure, Lenient};

use super::classified::Classified;
use super::closing::Closing;
use super::said::{Block, Said};
use super::stamp::Stamp;
use super::user::Wording;
use super::voice::{Listener, Source};
use crate::{Ignored, Line, Skipped};

#[derive(Debug, serde::Deserialize)]
struct Attaching<Read> {
    attachment: Read,
}

#[derive(Debug, serde::Deserialize)]
struct Hooked {
    #[serde(rename = "hookEvent")]
    event: Option<Lenient<Event>>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
enum Carried {
    QueuedCommand { prompt: Wording, origin: Option<Block<Source>> },
    AgentListingDelta,
    AutoMode,
    BashOutputAudienceNote,
    BatchingReminderSent,
    CommandPermissions,
    CompactFileReference,
    CredentialOrg,
    Date,
    DeferredToolsDelta,
    DeferredToolsRecord,
    EditedTextFile,
    Environment,
    File,
    HookAdditionalContext,
    HookBlockingError,
    HookNonBlockingError,
    HookPermissionDecision,
    HookSuccess,
    HookSystemMessage,
    Instructions,
    InvokedSkills,
    McpInstructionsDelta,
    Model,
    NestedMemory,
    PromptSnapshot,
    ReadTruncationNotice,
    RemoteSessionChange,
    SessionContext,
    SessionCronCarry,
    SilentTurnReminder,
    SkillListing,
    TaskReminder,
    TaskStatus,
    ThinkingDrop,
    TotalTokensReminder,
    UltrathinkEffort,
}

#[derive(Clone, Copy, Debug, serde::Deserialize, PartialEq, Eq)]
enum Event {
    SubagentStop,
    #[serde(other)]
    Other,
}

#[derive(Debug)]
pub(crate) struct Attached {
    stamp: Stamp,
    attachment: Block<Carried>,
    event: Option<Event>,
}

impl Attached {
    pub fn read(line: &Text) -> Result<Attached, JsonFailure> {
        let Attaching { attachment } = Json::read(line)?;
        let hooked: Attaching<Hooked> = Json::read(line)?;
        let event = hooked.attachment.event.and_then(|read| read.ignoring(Ignored::NotKnown));
        Ok(Attached { stamp: Json::read(line)?, attachment, event })
    }

    pub fn closing(&self) -> Closing {
        match (&self.attachment, self.event) {
            (Block::Known(Carried::PromptSnapshot), _)
            | (Block::Known(Carried::HookSuccess | Carried::HookNonBlockingError), Some(Event::SubagentStop)) => {
                Closing::Trails
            }
            (Block::Known(_) | Block::Unknown(_), _) => Closing::Leaves,
        }
    }
}

impl Carried {
    fn line(self, stamp: Stamp) -> Line {
        match self {
            Carried::QueuedCommand { prompt, origin } => Said::from(prompt).heard(Listener::new(stamp, origin)),
            Carried::AgentListingDelta
            | Carried::AutoMode
            | Carried::BashOutputAudienceNote
            | Carried::BatchingReminderSent
            | Carried::CommandPermissions
            | Carried::CompactFileReference
            | Carried::CredentialOrg
            | Carried::Date
            | Carried::DeferredToolsDelta
            | Carried::DeferredToolsRecord
            | Carried::EditedTextFile
            | Carried::Environment
            | Carried::File
            | Carried::HookAdditionalContext
            | Carried::HookBlockingError
            | Carried::HookNonBlockingError
            | Carried::HookPermissionDecision
            | Carried::HookSuccess
            | Carried::HookSystemMessage
            | Carried::Instructions
            | Carried::InvokedSkills
            | Carried::McpInstructionsDelta
            | Carried::Model
            | Carried::NestedMemory
            | Carried::PromptSnapshot
            | Carried::ReadTruncationNotice
            | Carried::RemoteSessionChange
            | Carried::SessionContext
            | Carried::SessionCronCarry
            | Carried::SilentTurnReminder
            | Carried::SkillListing
            | Carried::TaskReminder
            | Carried::TaskStatus
            | Carried::ThinkingDrop
            | Carried::TotalTokensReminder
            | Carried::UltrathinkEffort => Line::Skipped(Skipped::from(stamp)),
        }
    }
}

impl Classified for Attached {
    fn line(self) -> Line {
        match self.attachment {
            Block::Known(carried) => carried.line(self.stamp),
            Block::Unknown(unrecognised) => self.stamp.unrecognised(unrecognised),
        }
    }
}
