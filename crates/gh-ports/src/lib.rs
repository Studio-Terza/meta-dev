#![deny(clippy::wildcard_enum_match_arm)]

mod answers;
mod names;
mod requests;

pub use answers::{
    Attempted, Check, Closed, CommitMessage, Compared, Described, Found, Head, HeadName, JobId, Landing, Listed,
    Mergeability, Open, Opened, PullBody, PullState, Run, RunStatus, State, Viewed, Workflow, Workflowed,
};
pub use names::{CheckName, CommitSha, Named, Owner, PullNumber, Repository, RunId, Unhexed, Unnamed, Unowned};
pub use requests::{
    BodyEdit, BranchPull, BranchUpdate, CheckedOutPull, ChecksList, ChecksWatch, ClosedPulls, Compare, JobLog,
    MainHead, MutantsDispatch, OpenPulls, PullCreate, PullFiles, PullHead, PullList, PullMerge, RecentRuns, RemoteHead,
    RunAttempt, RunCancel, RunList,
};
