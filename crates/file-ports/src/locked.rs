use std::fs::{File, TryLockError};

use crate::{FileFailure, Location};

#[derive(Debug)]
pub struct Locked {
    file: Option<File>,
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
        Locked { file: Some(file), path: path.clone() }
    }

    pub(crate) fn remembered(path: &Location) -> Locked {
        Locked { file: None, path: path.clone() }
    }

    pub fn unlock(&self) -> Result<Unlocked, FileFailure> {
        self.file.as_ref().map(File::unlock).transpose()?;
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
