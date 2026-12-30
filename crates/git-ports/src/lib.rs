#![deny(clippy::wildcard_enum_match_arm)]

mod blamed;
mod branch;
mod checkout;
mod diff;
mod homes;
mod repository;
mod sha;
mod tip;

use cites::Cites;
use file_ports::Location;
use machine_derive::Request;

pub use branch::{Branch, Unbranched};
pub use checkout::Checkout;
pub use diff::{Diff, Range};
pub use homes::Homed;
pub use repository::{Repository, Unowned};
pub use sha::{CommitSha, Unhexed};
pub use tip::{Standing, Tip};

invariants::ignored! {
    pub(crate) enum Ignored {
        Unranged => "a hunk that counts from line zero, or past u32::MAX, has no lines to blame",
    }
}

#[derive(Debug)]
struct Git;

impl Git {
    const PROGRAM: &'static str = "git";
    const QUICK: u32 = 60;
    const NETWORK: u32 = 120;
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Git::PROGRAM, words("fetch", "origin", "main"), timeout = Git::NETWORK, answer = ran)]
pub struct Fetch {
    directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Git::PROGRAM,
    words("worktree", "add", "--detach", checkout.display(), "origin/main"),
    timeout = Git::NETWORK,
    answer = ran,
)]
pub struct WorktreeAdd {
    checkout: Location,
    directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Git::PROGRAM, answer = ran)]
pub enum WorktreeRemove {
    #[request(words("worktree", "remove", "."), timeout = Git::QUICK)]
    Here { directory: Location },
    #[request(words("worktree", "remove", "--force", checkout.display()), timeout = Git::NETWORK)]
    Forced { checkout: Location, directory: Location },
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Git::PROGRAM, words("worktree", "list", "--porcelain"), timeout = Git::QUICK, answer = listed(Checkout))]
pub struct WorktreeList {
    directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Git::PROGRAM, words("branch", "-D", branch), timeout = Git::QUICK, answer = ran)]
pub struct BranchDelete {
    branch: Branch,
    directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Git::PROGRAM, words("branch", "--show-current"), timeout = Git::QUICK, answer = listed(Branch))]
pub struct CurrentBranch {
    directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Git::PROGRAM, words("remote", "get-url", "origin"), timeout = Git::QUICK, answer = heard(Repository))]
pub struct OriginRemote {
    directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Git::PROGRAM,
    words("blame", "-l", "-s", "-L", range, base, "--", path.display()),
    timeout = Git::QUICK,
    answer = listed(CommitSha),
)]
pub struct Blame {
    range: Range,
    base: CommitSha,
    path: Location,
    directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Git::PROGRAM, words("log", "--no-walk", "--format=%B", commit), timeout = Git::QUICK, answer = heard(Cites))]
pub struct Log {
    commit: CommitSha,
    directory: Location,
}

impl Fetch {
    #[must_use]
    pub fn new(directory: Location) -> Fetch {
        Fetch { directory }
    }
}

impl WorktreeAdd {
    #[must_use]
    pub fn new(checkout: Location, directory: Location) -> WorktreeAdd {
        WorktreeAdd { checkout, directory }
    }
}

impl WorktreeList {
    #[must_use]
    pub fn new(directory: Location) -> WorktreeList {
        WorktreeList { directory }
    }
}

impl BranchDelete {
    #[must_use]
    pub fn new(branch: Branch, directory: Location) -> BranchDelete {
        BranchDelete { branch, directory }
    }
}

impl CurrentBranch {
    #[must_use]
    pub fn new(directory: Location) -> CurrentBranch {
        CurrentBranch { directory }
    }
}

impl OriginRemote {
    #[must_use]
    pub fn new(directory: Location) -> OriginRemote {
        OriginRemote { directory }
    }
}

impl Log {
    #[must_use]
    pub fn new(commit: CommitSha, directory: Location) -> Log {
        Log { commit, directory }
    }
}
