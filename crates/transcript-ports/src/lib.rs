#![deny(clippy::wildcard_enum_match_arm)]
mod agent_id;
mod authorship;
mod blank;
mod body;
mod cursor;
mod fed;
mod instant;
mod kind;
mod line;
mod project_slug;
mod read;
mod record;
mod session_id;
mod skipped;
mod step;
mod task_id;
mod turn;
mod unrecognised;
mod uuid;

pub use agent_id::AgentId;
pub use authorship::Authorship;
pub use blank::Blank;
pub use body::{Body, Malformed};
pub use cursor::Cursor;
pub use fed::Fed;
pub use instant::Instant;
pub use kind::Kind;
pub use line::Line;
pub use project_slug::ProjectSlug;
pub use read::Read;
pub use record::Record;
pub use session_id::SessionId;
pub use skipped::Skipped;
pub use step::{
    Call, MessageId, ModelName, Opening, Step, Tokens, Tool, ToolName, ToolUseId, Trigger, Usage, WorkingDirectory,
};
pub use task_id::TaskId;
pub use turn::Turn;
pub use unrecognised::Unrecognised;
pub use uuid::{Unbare, Uuid};

#[derive(thiserror::Error, Debug)]
pub(crate) enum Ignored {
    #[error("a line that does not parse as an entry is kept as an unreadable unrecognised line")]
    Unparsed,
    #[error("a body whose tag is not a known kind, or that does not read as its kind, is read as unrecognised")]
    NotKnown,
    #[error("a tool use that does not read as a TaskStop naming a task stops no task")]
    Unstopped,
    #[error("text pieces whose join passes u32::MAX bytes say nothing")]
    Oversized,
    #[error("an entry with no readable working directory ran in no known place")]
    Unplaced,
    #[error("a message with no readable id or usage is not a counted call")]
    Unspent,
    #[error("a tool input with no readable command or path names no target")]
    Untargeted,
}
