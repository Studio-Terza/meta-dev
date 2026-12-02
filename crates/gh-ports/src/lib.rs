#![deny(clippy::wildcard_enum_match_arm)]

mod answers;
mod requests;

pub use answers::{
    Attempted, Check, CommitMessage, Compared, Described, Found, Head, HeadName, JobId, Landed, Listed, Merge, Merging,
    Open, Opened, PullBody, PullState, Run, Running, State,
};
pub use requests::{
    BodyEdit, BranchPull, BranchUpdate, CheckedOutPull, ChecksList, ChecksWatch, Compare, JobLog, LabelEdit,
    MutantsRuns, OpenPulls, PullCreate, PullHead, PullLanded, PullList, PullMerging, RemoteHead, RunAttempt, RunCancel,
    RunList,
};
