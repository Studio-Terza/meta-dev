use std::fs::{File, TryLockError};

use crate::{FileFailure, Location};

#[derive(Debug)]
pub(crate) struct Lock(File);

#[derive(Debug)]
pub struct Locked {
    lock: Lock,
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

impl From<File> for Lock {
    fn from(file: File) -> Lock {
        Lock(file)
    }
}

impl Locked {
    pub(crate) fn holding(lock: Lock, path: &Location) -> Locked {
        Locked { lock, path: path.clone() }
    }

    pub fn unlock(&self) -> Result<Unlocked, FileFailure> {
        self.lock.0.unlock()?;
        Ok(Unlocked(self.path.clone()))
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
