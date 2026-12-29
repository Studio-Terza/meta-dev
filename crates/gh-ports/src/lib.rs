#![deny(clippy::wildcard_enum_match_arm)]

mod answers;
mod names;
mod requests;

pub use answers::{
    Attempted, Check, Closed, Compared, Described, Found, Head, HeadName, JobId, Listed, Mergeability, Open, PullBody,
    PullState, Run, RunStatus, State, Viewed, Workflow, Workflowed,
};
pub use git_ports::{CommitSha, Diff, Repository, Unhexed, Unowned};
pub use names::{CheckName, PullNumber, RunId, Unnamed};
pub use requests::{
    BodyEdit, BranchUpdate, CheckedOutPull, ChecksList, ClosedPulls, Compare, MainHead, MutantsDispatch, OpenPulls,
    PullDiff, PullFiles, PullHead, PullList, PullMerge, RecentRuns, RunAttempt, RunCancel, RunList,
};
