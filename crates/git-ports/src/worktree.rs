use std::fmt;
use std::str::FromStr;

use file_ports::Location;
use grammar::Listing;
use json_derive::Foreign;
use json_ports::{Json, JsonFailure};
use machine_derive::Request;
use newtype_derive::{Deserialize, Display};

use crate::Git;

#[derive(Foreign, Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct Worktree {
    path: Location,
    branch: Branch,
    upstream: Upstream,
}

#[derive(Deserialize, Display, Clone, Debug, PartialEq, Eq)]
struct Branch(String);

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum Upstream {
    #[serde(rename = "[gone]")]
    Gone,
    #[serde(other)]
    Kept,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Git::PROGRAM, words("fetch", "--prune", "origin"), timeout = Git::NETWORK, answer = ran)]
pub struct Fetch {
    directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Git::PROGRAM,
    words("for-each-ref", "--omit-empty", Worktree::FORMAT, "refs/heads"),
    timeout = Git::QUICK,
    answer = listed(Worktree),
)]
pub struct WorktreeList {
    directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = "find",
    words(path.display(), log.display(), "-mmin", "-1440", "-print", "-quit"),
    timeout = Git::QUICK,
    answer = heard(Quiet),
)]
pub struct QuietDay {
    path: Location,
    log: Location,
    directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(
    program = Git::PROGRAM,
    words("worktree", "remove", "--force", path.display()),
    timeout = Git::NETWORK,
    answer = ran,
)]
pub struct WorktreeRemove {
    path: Location,
    directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = Git::PROGRAM, words("branch", "-D", branch), timeout = Git::QUICK, answer = ran)]
pub struct BranchDelete {
    branch: Branch,
    directory: Location,
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quiet;

#[derive(Debug, thiserror::Error)]
#[error("a file or the branch changed within the day")]
pub struct Moving;

impl Fetch {
    #[must_use]
    pub fn new(directory: Location) -> Fetch {
        Fetch { directory }
    }
}

impl WorktreeList {
    #[must_use]
    pub fn new(directory: Location) -> WorktreeList {
        WorktreeList { directory }
    }
}

impl Worktree {
    const FORMAT: &'static str = "--format=%(if)%(worktreepath)%(then){\"path\":\"%(worktreepath)\",\
                                  \"branch\":\"%(refname:short)\",\"upstream\":\"%(upstream:track)\"}%(end)";
    const LOGS: &'static str = ".git/logs/refs/heads";

    #[must_use]
    pub fn beside(self, checkout: &Location) -> Option<Worktree> {
        (self.path != *checkout).then_some(self)
    }

    #[must_use]
    pub fn gone(self) -> Option<Worktree> {
        (self.upstream == Upstream::Gone).then_some(self)
    }

    #[must_use]
    pub fn day(&self, checkout: &Location) -> QuietDay {
        let log = checkout.join(Worktree::LOGS).join(self.branch.to_string());
        QuietDay { path: self.path.clone(), log, directory: checkout.clone() }
    }

    #[must_use]
    pub fn removal(&self, checkout: &Location) -> WorktreeRemove {
        WorktreeRemove { path: self.path.clone(), directory: checkout.clone() }
    }

    #[must_use]
    pub fn deletion(&self, checkout: &Location) -> BranchDelete {
        BranchDelete { branch: self.branch.clone(), directory: checkout.clone() }
    }
}

impl fmt::Display for Worktree {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} on {}", self.path.display(), self.branch)
    }
}

impl Listing for Worktree {
    type Item = Worktree;
    type Unread = JsonFailure;

    fn listed(printed: &str) -> Result<Vec<Worktree>, JsonFailure> {
        Json::every(printed).collect()
    }
}

impl FromStr for Quiet {
    type Err = Moving;

    fn from_str(printed: &str) -> Result<Quiet, Moving> {
        printed.is_empty().then_some(Quiet).ok_or(Moving)
    }
}
