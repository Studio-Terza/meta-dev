use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::{
    Bytes, Directory, FileFailure, Filed, Files, Kind, LockFailure, Locked, Removed, Size, Stamps, Text, Trailing,
};

#[derive(Clone, Copy, Debug, Default)]
pub struct Absent;

impl Absent {
    fn missing() -> FileFailure {
        FileFailure::Missing(io::Error::from(io::ErrorKind::NotFound))
    }
}

impl Files for Absent {
    fn read(&self, _path: &Path) -> Result<Bytes, FileFailure> {
        Err(Self::missing())
    }

    fn read_text(&self, _path: &Path) -> Result<Text, FileFailure> {
        Err(Self::missing())
    }

    fn read_from(&self, _path: &Path, _position: u64) -> Result<Bytes, FileFailure> {
        Err(Self::missing())
    }

    fn tail(&self, _path: &Path, _length: u64) -> Result<Trailing, FileFailure> {
        Err(Self::missing())
    }

    fn write(&self, _path: &Path, _bytes: Bytes) -> Result<Filed, FileFailure> {
        Err(Self::missing())
    }

    fn append(&self, _path: &Path, _bytes: &Bytes) -> Result<Filed, FileFailure> {
        Err(Self::missing())
    }

    fn create_directories(&self, _path: &Path) -> Result<Directory, FileFailure> {
        Err(Self::missing())
    }

    fn copy(&self, _from: &Path, _to: &Path) -> Result<Filed, FileFailure> {
        Err(Self::missing())
    }

    fn entries(&self, _directory: &Path) -> Result<Vec<PathBuf>, FileFailure> {
        Err(Self::missing())
    }

    fn canonical(&self, _path: &Path) -> Result<PathBuf, FileFailure> {
        Err(Self::missing())
    }

    fn kind(&self, _path: &Path) -> Kind {
        Kind::Missing
    }

    fn size(&self, _path: &Path) -> Result<Size, FileFailure> {
        Err(Self::missing())
    }

    fn stamps(&self, _path: &Path) -> Result<Stamps, FileFailure> {
        Err(Self::missing())
    }

    fn touched(&self, _path: &Path) -> Result<SystemTime, FileFailure> {
        Err(Self::missing())
    }

    fn remove(&self, _path: &Path) -> Result<Removed, FileFailure> {
        Err(Self::missing())
    }

    fn lock(&self, _path: &Path) -> Result<Locked, LockFailure> {
        Err(LockFailure::Failed(Self::missing()))
    }
}
