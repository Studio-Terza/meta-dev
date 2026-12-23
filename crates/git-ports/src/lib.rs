#![deny(clippy::wildcard_enum_match_arm)]

mod branch;
mod sha;

use std::convert::Infallible;

use file_ports::{Location, Text};
use grammar::Grammar;
use grammar::git::{Blames, Range, Worktrees};
use grammar::github::Remote;
use json_derive::Foreign;
use machine_derive::Request;

pub use branch::{Branch, Unbranched};
pub use sha::CommitSha;

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "git", words("fetch", "origin", "main"), timeout = 120, answer = ran)]
pub struct Fetch {
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "git",
    words("worktree", "add", "--detach", checkout, "origin/main"),
    timeout = 120,
    answer = ran,
)]
pub struct WorktreeAdd {
    pub checkout: Location,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "git", answer = ran)]
pub enum WorktreeRemove {
    #[request(words("worktree", "remove", "."), timeout = 60)]
    Here { directory: Location },
    #[request(words("worktree", "remove", "--force", checkout), timeout = 120)]
    Forced { checkout: Location, directory: Location },
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "git", words("worktree", "list", "--porcelain"), timeout = 60, answer = heard(Worktrees))]
pub struct WorktreeList {
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "git", words("branch", "-D", branch), timeout = 60, answer = ran)]
pub struct BranchDelete {
    pub branch: Branch,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "git", words("branch", "--show-current"), timeout = 60, answer = heard(Branch))]
pub struct CurrentBranch {
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "git", words("remote", "get-url", "origin"), timeout = 60, answer = heard(Remote))]
pub struct OriginRemote {
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "git",
    words("blame", "-l", "-s", "-L", range, base, "--", path),
    timeout = 60,
    answer = heard(Blames),
)]
pub struct Blame {
    pub range: Range,
    pub base: CommitSha,
    pub path: Location,
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "git", words("log", "--no-walk", "--format=%B", commit), timeout = 60, answer = heard(Logged))]
pub struct Log {
    pub commit: CommitSha,
    pub directory: Location,
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Logged(Text);

impl Grammar for Logged {
    type Unread = Infallible;

    fn parsed(printed: &Text) -> Result<Logged, Infallible> {
        Ok(Logged(printed.clone()))
    }
}

impl Logged {
    pub fn said<Held>(&self, built: impl FnOnce(&Text) -> Held) -> Held {
        built(&self.0)
    }
}
