use crate::{Fed, Record, Skipped, TaskId, Unrecognised};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    Said(Record),
    Fed(Fed),
    Ended(TaskId),
    Skipped(Skipped),
    Unrecognised(Unrecognised),
}
