#![deny(clippy::wildcard_enum_match_arm)]

mod answers;
mod names;
mod requests;

pub use answers::{
    Attempted, Check, CommitMessage, Compared, Described, Found, Head, HeadName, JobId, Landed, Listed, Merge,
    Mergeability, Merging, Open, Opened, PullBody, PullState, Run, RunStatus, Running, State, Workflow, Workflowed,
};
pub use names::{CheckName, CommitSha, PullNumber, Unhexed, Unnamed};
pub use requests::{
    BodyEdit, BranchPull, BranchUpdate, CheckedOutPull, ChecksList, ChecksWatch, Compare, JobLog, MutantsDispatch,
    MutantsRuns, OpenPulls, PullCreate, PullHead, PullLanded, PullList, PullMerging, RecentRuns, RemoteHead,
    RunAttempt, RunList,
};
