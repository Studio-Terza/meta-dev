use console_ports::Shown;
use file_ports::Joint;
use gh_ports::CommitSha;
use newtype_derive::Newtype;

use super::failure::Failure;
use super::uttered::Uttered;
use crate::Outcome;

#[derive(Newtype, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Built(Option<CommitSha>);

impl Built {
    pub(crate) fn uttered(self) -> Result<Uttered, Failure> {
        let head = self.0.ok_or(Failure::Unversioned)?;
        Ok(Uttered::new(Shown::said(Joint::Lines.joining([head])), Ok(Outcome::Versioned)))
    }
}
