use file_ports::Location;

use crate::{Branch, BranchDelete, CommitSha};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tip {
    branch: Branch,
    head: CommitSha,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Standing {
    Same,
    Moved,
    Elsewhere,
}

impl Tip {
    #[must_use]
    pub fn new(branch: Branch, head: CommitSha) -> Tip {
        Tip { branch, head }
    }

    #[must_use]
    pub fn against(&self, other: &Tip) -> Standing {
        match (self.branch == other.branch, self.head == other.head) {
            (true, true) => Standing::Same,
            (true, false) => Standing::Moved,
            (false, _) => Standing::Elsewhere,
        }
    }

    #[must_use]
    pub fn deletion(&self, directory: Location) -> BranchDelete {
        BranchDelete::new(self.branch.clone(), directory)
    }
}
