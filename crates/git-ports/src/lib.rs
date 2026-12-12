#![deny(clippy::wildcard_enum_match_arm)]

mod branch;
mod sha;

use std::convert::Infallible;
use std::num::NonZeroU32;

use derive::Foreign;
use file_ports::Location;
use grammar::Grammar;
use grammar::git::{Blames, Worktrees};
use grammar::lines::Lines;
use machine::Request;

pub use branch::{Branch, Unbranched};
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

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Git::PROGRAM,
    words("blame", "-l", "-s", "-L", format!("{from},+{lines}"), base, "--", path.display()),
    timeout = Git::QUICK,
    answer = heard(Blamed),
)]
pub struct Blame {
    pub from: NonZeroU32,
    pub lines: NonZeroU32,
    pub base: CommitSha,
    pub path: Location,
    pub directory: Location,
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Blamed(String);

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Git::PROGRAM, words("log", "--no-walk", "--format=%B", commit), timeout = Git::QUICK, answer = heard(Logged))]
pub struct Log {
    pub commit: CommitSha,
    pub directory: Location,
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Logged(String);

impl Grammar<'_> for Blamed {
    type Unread = Infallible;

    fn parsed(printed: &str) -> Result<Blamed, Infallible> {
        Ok(Blamed(printed.to_owned()))
    }
}

impl Blamed {
    #[must_use]
    pub fn blames(&self) -> Blames<'_> {
        Blames::from(self.0.as_str())
    }
}

impl Grammar<'_> for Logged {
    type Unread = Infallible;

    fn parsed(printed: &str) -> Result<Logged, Infallible> {
        Ok(Logged(printed.to_owned()))
    }
}

impl AsRef<str> for Logged {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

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
