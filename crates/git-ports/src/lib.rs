#![deny(clippy::wildcard_enum_match_arm)]

mod branch;

use std::convert::Infallible;
use std::path::PathBuf;

use dispatch_ports::{Heard, Printed};
use grammar::git::Worktrees;
use grammar::lines::Lines;
use port_core::Request;

pub use branch::{Branch, Unbranched};

#[derive(Debug)]
struct Git;

impl Git {
    const PROGRAM: &'static str = "git";
}

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[request(program = Git::PROGRAM, words("fetch", "origin", "main"), answer = ran)]
pub struct Fetch;

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Git::PROGRAM, words("worktree", "add", "--detach", checkout.display(), "origin/main"), answer = ran)]
pub struct WorktreeAdd {
    pub checkout: PathBuf,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Git::PROGRAM, answer = ran)]
pub enum WorktreeRemove {
    #[request(words("worktree", "remove", "."))]
    Here,
    #[request(words("worktree", "remove", "--force", checkout.display()))]
    Forced { checkout: PathBuf },
}

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[request(program = Git::PROGRAM, words("worktree", "list", "--porcelain"), answer = heard(Listing))]
pub struct WorktreeList;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing(Printed);

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[request(program = Git::PROGRAM, words("status", "--short"), answer = heard(Changes))]
pub struct StatusShort;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Changes(Vec<String>);

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[request(program = Git::PROGRAM, words("rev-parse", "--verify", "--quiet", "MERGE_HEAD"), answer = ran)]
pub struct MergeHead;

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Git::PROGRAM, words("branch", "-D", branch), answer = ran)]
pub struct BranchDelete {
    pub branch: Branch,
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
        Worktrees::from(self.0.as_ref())
    }
}

impl Heard for Changes {
    type Unheard = Infallible;

    fn heard(printed: &Printed) -> Result<Changes, Infallible> {
        Ok(Changes(Lines::from(printed.as_ref()).into_iter().collect()))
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
