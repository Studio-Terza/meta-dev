#![deny(clippy::wildcard_enum_match_arm)]

mod agent;

pub use agent::{Agent, AgentLoad, AgentUnload, Label, Unlisted, Unwritten};

use digest_ports::Unhexed;
use file_ports::{Location, Text};
use gh_ports::CommitSha;
use grammar::Grammar;
use grammar::lines::Lines;
use json_derive::Foreign;
use machine_derive::Request;
use newtype_derive::Newtype;

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "design", words("--workspace", ".", "hook", "--install"), timeout = 120, answer = ran)]
pub struct HookInstall {
    pub directory: Location,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "design", words("version"), timeout = 10, answer = heard(Versioned))]
pub struct InstalledHead {
    pub directory: Location,
}

#[derive(Newtype, Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Versioned(CommitSha);

#[derive(Debug, thiserror::Error)]
pub enum Unversioned {
    #[error("design version printed nothing")]
    Empty,
    #[error("design version printed no commit sha")]
    Unhexed(#[from] Unhexed),
}

impl Grammar for Versioned {
    type Unread = Unversioned;

    fn parsed(printed: &Text) -> Result<Versioned, Unversioned> {
        let first = Lines::from(printed).into_iter().next().ok_or(Unversioned::Empty)?;
        Ok(Versioned(first.as_ref().parse()?))
    }
}
