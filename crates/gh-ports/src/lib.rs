#![deny(clippy::wildcard_enum_match_arm)]

mod answers;
mod names;
mod requests;

pub use answers::{
    Attempted, Check, Closed, CommitMessage, Compared, Described, Diff, Found, Head, HeadName, JobId, Listed,
    Mergeability,
    Open, Opened, PullBody, PullState, Run, RunStatus, State, Viewed, Workflow, Workflowed,
};
pub use git_ports::{CommitSha, Unhexed};
pub use names::{CheckName, Named, Owner, PullNumber, Repository, RunId, Unnamed, Unowned};
pub use requests::{
    BodyEdit, BranchPull, BranchUpdate, CheckedOutPull, ChecksList, ChecksWatch, ClosedPulls, Compare, JobLog,
    MainHead, MutantsDispatch, OpenPulls, PullCreate, PullDiff, PullFiles, PullHead, PullList, PullMerge, RecentRuns, RemoteHead,
    RunAttempt, RunCancel, RunList,
};
