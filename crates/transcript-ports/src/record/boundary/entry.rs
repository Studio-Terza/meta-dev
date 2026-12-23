mod assistant;
mod attachment;
mod classified;
mod closing;
mod said;
mod stamp;
mod user;
mod voice;

use file_ports::Text;
use invariants::Ignoring;
use json_ports::{Json, JsonFailure};
use port_derive::Protocol;

use crate::step::Step;
use crate::{Ignored, Line, Unrecognised};
use assistant::Assistant;
use attachment::Attached;
use classified::Classified;
pub(crate) use closing::Closing;
use stamp::Passing;
use user::User;

#[derive(Debug)]
pub(crate) enum Known {
    User(User),
    Assistant(Assistant),
    Attachment(Attached),
    Passing(Passing),
}

#[derive(serde::Deserialize, Clone, Copy, Debug)]
struct Kinded {
    #[serde(rename = "type")]
    tag: Tag,
}

#[derive(serde::Deserialize, Clone, Copy, Debug)]
#[serde(rename_all = "kebab-case")]
enum Tag {
    User,
    Assistant,
    Attachment,
    AiTitle,
    ApiRequest,
    ApiRequestBlob,
    ApiRequestShape,
    ArtifactAutoreactLedger,
    ArtifactCommentMonitor,
    AtisLatch,
    CostState,
    FileHistoryDelta,
    FileHistorySnapshot,
    FrameLink,
    LastPrompt,
    Launched,
    Mode,
    PermissionMode,
    PrLink,
    QueueOperation,
    Result,
    Started,
    Summary,
    System,
    ToolsUsed,
}

#[derive(Protocol, Debug)]
#[protocol(name = "claude-code-transcript")]
pub(crate) enum Entry {
    Known(Known),
    Unknown(Unrecognised),
}

impl Entry {
    pub fn steps(&self) -> Vec<Step> {
        match self {
            Entry::Known(Known::User(user)) => user.step().into_iter().collect(),
            Entry::Known(Known::Assistant(assistant)) => assistant.steps(),
            Entry::Known(Known::Attachment(_) | Known::Passing(_)) | Entry::Unknown(_) => Vec::new(),
        }
    }

    pub fn closing(&self) -> Closing {
        match self {
            Entry::Known(Known::Assistant(assistant)) => assistant.closing(),
            Entry::Known(Known::Attachment(attached)) => attached.closing(),
            Entry::Known(Known::User(_) | Known::Passing(_)) | Entry::Unknown(_) => Closing::Leaves,
        }
    }
}

impl Known {
    fn read(line: &Text) -> Option<Known> {
        let Kinded { tag } = Json::read(line).ignoring(Ignored::NotKnown)?;
        let read = match tag {
            Tag::User => User::read(line).map(Known::User),
            Tag::Assistant => Assistant::read(line).map(Known::Assistant),
            Tag::Attachment => Attached::read(line).map(Known::Attachment),
            Tag::AiTitle
            | Tag::ApiRequest
            | Tag::ApiRequestBlob
            | Tag::ApiRequestShape
            | Tag::ArtifactAutoreactLedger
            | Tag::ArtifactCommentMonitor
            | Tag::AtisLatch
            | Tag::CostState
            | Tag::FileHistoryDelta
            | Tag::FileHistorySnapshot
            | Tag::FrameLink
            | Tag::LastPrompt
            | Tag::Launched
            | Tag::Mode
            | Tag::PermissionMode
            | Tag::PrLink
            | Tag::QueueOperation
            | Tag::Result
            | Tag::Started
            | Tag::Summary
            | Tag::System
            | Tag::ToolsUsed => Json::read(line).map(Known::Passing),
        };
        read.ignoring(Ignored::NotKnown)
    }
}

impl Entry {
    pub fn read(line: &Text) -> Result<Entry, JsonFailure> {
        Known::read(line).map_or_else(|| Json::read(line).map(Entry::Unknown), |known| Ok(Entry::Known(known)))
    }
}

impl From<Known> for Option<Line> {
    fn from(known: Known) -> Option<Line> {
        match known {
            Known::User(user) => user.heard(),
            Known::Assistant(assistant) => assistant.heard(),
            Known::Attachment(attached) => attached.heard(),
            Known::Passing(passing) => passing.line(),
        }
    }
}

impl From<Entry> for Option<Line> {
    fn from(entry: Entry) -> Option<Line> {
        match entry {
            Entry::Known(known) => Option::<Line>::from(known),
            Entry::Unknown(unrecognised) => Some(Line::Unrecognised(unrecognised)),
        }
    }
}
