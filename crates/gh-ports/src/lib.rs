#![deny(clippy::wildcard_enum_match_arm)]

mod answers;
mod requests;

pub use answers::{
    Attempted, Check, CommitMessage, Compared, Found, Head, HeadName, JobId, Landed, Listed, Merge, Merging, Opened,
    PullState, Run, Running, State,
};
pub use requests::{
    BranchPull, ChecksList, ChecksWatch, Compare, JobLog, LabelEdit, MutantsRuns, PullCreate, PullHead, PullLanded,
    PullList, PullMerging, RemoteHead, RunAttempt, RunCancel, RunList,
};
