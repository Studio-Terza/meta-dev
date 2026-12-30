use std::fs::{File, TryLockError};

use crate::{FileFailure, Location};

#[derive(Debug)]
pub struct Locked {
    file: File,
    path: Location,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unlocked(Location);

#[derive(Debug, thiserror::Error)]
pub enum LockFailure {
    #[error("the lock is held by another holder")]
    Taken,
    #[error(transparent)]
    Failed(#[from] FileFailure),
}

impl Locked {
    pub(crate) fn holding(file: File, path: &Location) -> Locked {
        Locked { file, path: path.clone() }
    }

    pub fn unlock(&self) -> Result<Unlocked, FileFailure> {
        self.file.unlock()?;
        Ok(Unlocked(self.path.clone()))
    }
}

impl PartialEq<Location> for Locked {
    fn eq(&self, path: &Location) -> bool {
        self.path == *path
    }
}

impl From<TryLockError> for LockFailure {
    fn from(refused: TryLockError) -> LockFailure {
        match refused {
            TryLockError::WouldBlock => LockFailure::Taken,
            TryLockError::Error(source) => LockFailure::Failed(FileFailure::from(source)),
        }
    }
}
