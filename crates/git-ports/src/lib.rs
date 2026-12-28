#![deny(clippy::wildcard_enum_match_arm)]

mod blamed;
mod branch;
mod checkout;
mod diff;
mod repository;
mod sha;

use cites::Cites;
use file_ports::Location;
use machine_derive::Request;

pub use blamed::Blamed;
pub use branch::{Branch, Unbranched};
pub use checkout::{Checkout, Checkouts};
pub use diff::{Diff, Range};
pub use repository::{Named, Owner, Repository, Unowned};
pub use sha::{CommitSha, Unhexed};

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
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Git::PROGRAM,
    words("worktree", "add", "--detach", checkout.display(), "origin/main"),
    timeout = Git::NETWORK,
    answer = ran,
)]
pub struct WorktreeAdd {
    pub checkout: Location,
    pub directory: Location,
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
#[request(program = Git::PROGRAM, words("worktree", "list", "--porcelain"), timeout = Git::QUICK, answer = heard(Checkouts))]
pub struct WorktreeList {
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Git::PROGRAM, words("branch", "-D", branch), timeout = Git::QUICK, answer = ran)]
pub struct BranchDelete {
    pub branch: Branch,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Git::PROGRAM, words("branch", "--show-current"), timeout = Git::QUICK, answer = heard(Branch))]
pub struct CurrentBranch {
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Git::PROGRAM, words("remote", "get-url", "origin"), timeout = Git::QUICK, answer = heard(Repository))]
pub struct OriginRemote {
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Git::PROGRAM,
    words("blame", "-l", "-s", "-L", range, base, "--", path.display()),
    timeout = Git::QUICK,
    answer = heard(Blamed),
)]
pub struct Blame {
    pub range: Range,
    pub base: CommitSha,
    pub path: Location,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Git::PROGRAM, words("log", "--no-walk", "--format=%B", commit), timeout = Git::QUICK, answer = heard(Cites))]
pub struct Log {
    pub commit: CommitSha,
    pub directory: Location,
}
