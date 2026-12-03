#![deny(clippy::wildcard_enum_match_arm)]

mod answers;
mod names;
mod requests;

pub use answers::{
    Attempted, Check, Closed, CommitMessage, Compared, Described, Found, Head, HeadName, JobId, Landed, Listed,
    Mergeability, Open, Opened, PullBody, PullState, Run, RunStatus, State, Workflow, Workflowed,
};
pub use names::{CheckName, CommitSha, PullNumber, RunId, Unhexed, Unnamed};
pub use requests::{
    BodyEdit, BranchPull, BranchUpdate, CheckedOutPull, ChecksList, ChecksWatch, ClosedPulls, Compare, JobLog,
    MainHead, MutantsDispatch, OpenPulls, PullCreate, PullHead, PullLanded, PullList, PullMerge, RecentRuns,
    RemoteHead, RunAttempt, RunCancel, RunList,
};
