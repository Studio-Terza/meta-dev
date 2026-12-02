use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};

use crate::FileFailure;

#[derive(Debug)]
pub struct Locked {
    file: File,
    path: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unlocked(PathBuf);

#[derive(Debug, thiserror::Error)]
pub enum LockFailure {
    #[error("the lock is held by another holder")]
    Taken,
    #[error(transparent)]
    Failed(#[from] FileFailure),
}

impl Locked {
    pub(crate) fn holding(file: File, path: &Path) -> Locked {
        Locked { file, path: path.to_path_buf() }
    }

    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn unlock(&self) -> Result<Unlocked, FileFailure> {
        self.file.unlock()?;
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
