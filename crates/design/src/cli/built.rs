use console_ports::Shown;
use digest_ports::Unhexed;
use gh_ports::CommitSha;
use invariants::Ignoring;

use super::failure::Failure;
use super::request::ignored::Ignored;
use super::uttered::Uttered;
use crate::Outcome;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Built(Option<CommitSha>);

impl Built {
    pub(crate) fn uttered(self) -> Result<Uttered, Failure> {
        let head = self.0.ok_or(Failure::Unversioned)?;
        Ok(Uttered::new(Shown::said(format!("{head}\n")), Ok(Outcome::Versioned)))
    }
}

impl From<Option<Result<CommitSha, Unhexed>>> for Built {
    fn from(head: Option<Result<CommitSha, Unhexed>>) -> Built {
        Built(head.and_then(|parsed| parsed.ignoring(Ignored::Unversioned)))
    }
}
