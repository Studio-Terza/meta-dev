#![deny(clippy::wildcard_enum_match_arm)]

mod branch;

use std::convert::Infallible;

use file_ports::Location;
use grammar::Grammar;
use grammar::git::Worktrees;
use grammar::lines::Lines;
use json_derive::Foreign;
use machine_derive::Request;

pub use branch::{Branch, Unbranched};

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
#[request(program = Git::PROGRAM, words("worktree", "list", "--porcelain"), timeout = Git::QUICK, answer = heard(Listing))]
pub struct WorktreeList {
    pub directory: Location,
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Listing(String);

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Git::PROGRAM, words("status", "--short"), timeout = Git::QUICK, answer = heard(Changes))]
pub struct StatusShort {
    pub directory: Location,
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Changes(Vec<String>);

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Git::PROGRAM,
    words("rev-parse", "--verify", "--quiet", "MERGE_HEAD"),
    timeout = Git::QUICK,
    answer = ran,
)]
pub struct MergeHead {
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
#[request(program = Git::PROGRAM, words("remote", "get-url", "origin"), timeout = Git::QUICK, answer = heard(Remote))]
pub struct OriginRemote {
    pub directory: Location,
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Remote(String);

impl Grammar<'_> for Remote {
    type Unread = Infallible;

    fn parsed(printed: &str) -> Result<Remote, Infallible> {
        Ok(Remote(printed.to_owned()))
    }
}

impl Remote {
    #[must_use]
    pub fn url(&self) -> &str {
        &self.0
    }
}

impl Grammar<'_> for Listing {
    type Unread = Infallible;

    fn parsed(printed: &str) -> Result<Listing, Infallible> {
        Ok(Listing(printed.to_owned()))
    }
}

impl Listing {
    #[must_use]
    pub fn worktrees(&self) -> Worktrees<'_> {
        Worktrees::from(self.0.as_str())
    }
}

impl Grammar<'_> for Changes {
    type Unread = Infallible;

    fn parsed(printed: &str) -> Result<Changes, Infallible> {
        Ok(Changes(Lines::from(printed).into_iter().collect()))
    }
}

impl Changes {
    #[must_use]
    pub fn dirty(self) -> Option<Changes> {
        (!self.0.is_empty()).then_some(self)
    }

    #[must_use]
    pub fn lines(&self) -> &[String] {
        &self.0
    }
}
