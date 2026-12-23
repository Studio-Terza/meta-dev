#![deny(clippy::wildcard_enum_match_arm)]

mod answers;
mod names;
mod requests;

pub use answers::{
    Attempted, Check, Closed, Compared, Described, Found, Head, JobId, Listed, Mergeability, Open, Opened, PullBody,
    PullState, Run, RunStatus, Standing, State, Viewed, Workflow, Workflowed,
};
pub use git_ports::CommitSha;
pub use names::{CheckName, PullNumber, Repository, RunId, Unnamed, Unowned};
pub use requests::{
    BodyEdit, BranchPull, BranchUpdate, CheckedOutPull, ChecksList, ChecksWatch, ClosedPulls, Compare, MutantsDispatch,
    OpenPulls, PullDiff, PullFiles, PullHead, PullList, PullMerge, RecentRuns, Reference, RemoteHead, RunAttempt,
    RunCancel, RunList,
};
