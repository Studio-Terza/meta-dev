#![deny(clippy::wildcard_enum_match_arm)]

mod agent;

pub use agent::{Agent, AgentLoad, AgentUnload, Unlisted};

use file_ports::Location;
use gh_ports::{CommitSha, Unhexed};
use grammar::Grammar;
use grammar::lines::Lines;
use json_derive::Foreign;
use machine_derive::Request;

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "design", words("--workspace", ".", "hook", "--install"), timeout = 120, answer = ran)]
pub struct HookInstall {
    directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "design", words("version"), timeout = 10, answer = heard(Versioned))]
pub struct InstalledHead {
    directory: Location,
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Versioned(CommitSha);

#[derive(Debug, thiserror::Error)]
pub enum Unversioned {
    #[error("design version printed nothing")]
    Empty,
    #[error("design version printed no commit sha")]
    Unhexed(#[from] Unhexed),
}

impl HookInstall {
    #[must_use]
    pub fn new(directory: Location) -> HookInstall {
        HookInstall { directory }
    }
}

impl InstalledHead {
    #[must_use]
    pub fn new(directory: Location) -> InstalledHead {
        InstalledHead { directory }
    }
}

impl From<CommitSha> for Versioned {
    fn from(head: CommitSha) -> Versioned {
        Versioned(head)
    }
}

impl Grammar for Versioned {
    type Unread = Unversioned;

    fn parsed(printed: &str) -> Result<Versioned, Unversioned> {
        let first = Lines::from(printed).into_iter().next().ok_or(Unversioned::Empty)?;
        Ok(Versioned(first.parse()?))
    }
}
