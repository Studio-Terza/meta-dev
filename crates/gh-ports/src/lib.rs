#![deny(clippy::wildcard_enum_match_arm)]

mod answers;
mod names;
mod requests;

pub use answers::{
    Attempted, Check, Compared, Conclusion, Found, HeadName, Mergeability, Progress, PullBody, PullState, RunStatus,
    Workflow,
};
pub use git_ports::{CommitSha, Diff, Repository, Unhexed, Unowned};
pub use names::{CheckName, PullNumber, RunId, Tried, Unnamed};
pub use requests::{
    BodyEdit, BranchUpdate, CheckedOutPull, ChecksList, ClosedPulls, Compare, MainHead, MutantsDispatch, OpenPulls,
    PullDiff, PullFiles, PullHead, PullList, PullMerge, RecentRuns, Run, RunAttempt, RunCancel, RunList,
};
