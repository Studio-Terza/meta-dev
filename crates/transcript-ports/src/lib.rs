#![deny(clippy::wildcard_enum_match_arm)]
mod authorship;
mod blank;
mod body;
mod fed;
mod instant;
mod line;
mod project_slug;
mod read;
mod read_to;
mod record;
mod session_id;
mod session_records;
mod step;
mod uuid;

pub use authorship::Authorship;
pub use blank::Blank;
pub use body::{Body, Malformed};
pub use fed::{Fed, Stop};
pub use instant::Instant;
pub use line::Line;
pub use project_slug::ProjectSlug;
pub use read::Read;
pub use read_to::{ReadTo, SessionCursors};
pub use record::Record;
pub use session_id::SessionId;
pub use session_records::{Reach, SessionRecords};
pub use step::{
    Call, MessageId, ModelName, Opening, Step, Tokens, Tool, ToolName, ToolUseId, Trigger, Usage, WorkingDirectory,
};
pub use uuid::{Unbare, Uuid};

invariants::ignored! {
    pub(crate) enum Ignored {
        Unparsed => "a line that does not parse as an entry is passed over",
        Oversized => "text pieces whose join passes u32::MAX bytes say nothing",
    }
}
