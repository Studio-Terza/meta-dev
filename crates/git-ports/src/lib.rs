#![deny(clippy::wildcard_enum_match_arm)]

mod branch;

use std::convert::Infallible;
use std::path::PathBuf;

use dispatch_ports::{Heard, Printed};
use grammar::git::Worktrees;
use grammar::lines::Lines;
use machine::Request;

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
    pub directory: PathBuf,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Git::PROGRAM,
    words("worktree", "add", "--detach", checkout.display(), "origin/main"),
    timeout = Git::NETWORK,
    answer = ran,
)]
pub struct WorktreeAdd {
    pub checkout: PathBuf,
    pub directory: PathBuf,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Git::PROGRAM, answer = ran)]
pub enum WorktreeRemove {
    #[request(words("worktree", "remove", "."), timeout = Git::QUICK)]
    Here { directory: PathBuf },
    #[request(words("worktree", "remove", "--force", checkout.display()), timeout = Git::NETWORK)]
    Forced { checkout: PathBuf, directory: PathBuf },
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Git::PROGRAM, words("worktree", "list", "--porcelain"), timeout = Git::QUICK, answer = heard(Listing))]
pub struct WorktreeList {
    pub directory: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing(Printed);

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Git::PROGRAM, words("status", "--short"), timeout = Git::QUICK, answer = heard(Changes))]
pub struct StatusShort {
    pub directory: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Changes(Vec<String>);

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Git::PROGRAM,
    words("rev-parse", "--verify", "--quiet", "MERGE_HEAD"),
    timeout = Git::QUICK,
    answer = ran,
)]
pub struct MergeHead {
    pub directory: PathBuf,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Git::PROGRAM, words("branch", "-D", branch), timeout = Git::QUICK, answer = ran)]
pub struct BranchDelete {
    pub branch: Branch,
    pub directory: PathBuf,
}

impl Heard for Listing {
    type Unheard = Infallible;

    fn heard(printed: &Printed) -> Result<Listing, Infallible> {
        Ok(Listing(printed.clone()))
    }
}

impl Listing {
    #[must_use]
    pub fn worktrees(&self) -> Worktrees<'_> {
        Worktrees::from(self.0.read())
    }
}

impl Heard for Changes {
    type Unheard = Infallible;

    fn heard(printed: &Printed) -> Result<Changes, Infallible> {
        Ok(Changes(Lines::from(printed.read()).into_iter().collect()))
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
