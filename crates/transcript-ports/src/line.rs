use port_core::Protocol;

use crate::{Fed, Record, Skipped, TaskId, Unrecognised};

#[derive(Protocol, Clone, Debug, PartialEq, Eq)]
#[protocol(name = "claude-code-transcript")]
pub enum Line {
    Said(Record),
    Fed(Fed),
    Ended(TaskId),
    Skipped(Skipped),
    Unrecognised(Unrecognised),
}
