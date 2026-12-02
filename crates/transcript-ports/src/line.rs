use port_core::Protocol;

use crate::{Record, Skipped, TaskId, Unrecognised};

#[derive(Protocol, Clone, Debug, PartialEq, Eq)]
#[protocol(name = "claude-code-transcript")]
pub enum Line {
    Said(Record),
    Ended(TaskId),
    Skipped(Skipped),
    Unrecognised(Unrecognised),
}
