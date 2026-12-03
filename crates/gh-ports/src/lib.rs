#![deny(clippy::wildcard_enum_match_arm)]

mod answers;
mod names;
mod requests;

pub use answers::{
    Attempted, Check, CommitMessage, Compared, Described, Found, Head, HeadName, JobId, Landed, Listed, Mergeability,
    Merged, Open, Opened, PullBody, PullState, Run, RunStatus, State, Workflow, Workflowed,
};
pub use names::{CheckName, CommitSha, PullNumber, RunId, Unhexed, Unnamed};
pub use requests::{
    BodyEdit, BranchPull, BranchUpdate, CheckedOutPull, ChecksList, ChecksWatch, Compare, JobLog, MainHead,
    MergedPulls, MutantsDispatch, OpenPulls, PullCreate, PullHead, PullLanded, PullList, PullMerge, RecentRuns,
    RemoteHead, RunAttempt, RunCancel, RunList,
};
