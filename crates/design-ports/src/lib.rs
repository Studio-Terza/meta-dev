#![deny(clippy::wildcard_enum_match_arm)]

use dispatch_ports::{Heard, Printed, Started};
use file_ports::Location;
use gh_ports::{CommitSha, Unhexed};
use grammar::lines::Lines;
use machine::Request;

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

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[request(program = "design", words("--workspace", ".", "consolidate"), detached, answer = heard(Started))]
pub struct Consolidation {
    pub directory: Location,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Versioned(CommitSha);

#[derive(Debug, thiserror::Error)]
pub enum Unversioned {
    #[error("design version printed nothing")]
    Empty,
    #[error("design version printed no commit sha")]
    Unhexed(#[from] Unhexed),
}

impl Versioned {
    #[must_use]
    pub fn head(self) -> CommitSha {
        self.0
    }
}

impl Heard for Versioned {
    type Unheard = Unversioned;

    fn heard(printed: &Printed) -> Result<Versioned, Unversioned> {
        let first = Lines::from(printed.read()).into_iter().next().ok_or(Unversioned::Empty)?;
        Ok(Versioned(first.parse()?))
    }
}
