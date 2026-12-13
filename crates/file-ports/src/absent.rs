use std::io;
use std::time::SystemTime;

use crate::{
    Bytes, Directory, FileFailure, Filed, Files, Kind, Location, LockFailure, Locked, Removed, Size, Stamps, Text,
    Trailing,
};

#[derive(Clone, Copy, Debug, Default)]
pub struct Absent;

impl Absent {
    fn missing() -> FileFailure {
        FileFailure::Missing(io::Error::from(io::ErrorKind::NotFound))
    }
}

impl Files for Absent {
    fn read(&self, _path: &Location) -> Result<Bytes, FileFailure> {
        Err(Self::missing())
    }

    fn read_text(&self, _path: &Location) -> Result<Text, FileFailure> {
        Err(Self::missing())
    }

    fn read_from(&self, _path: &Location, _position: Size) -> Result<Bytes, FileFailure> {
        Err(Self::missing())
    }

    fn tail(&self, _path: &Location, _length: Size) -> Result<Trailing, FileFailure> {
        Err(Self::missing())
    }

    fn write(&self, _path: &Location, _bytes: Bytes) -> Result<Filed, FileFailure> {
        Err(Self::missing())
    }

    fn append(&self, _path: &Location, _bytes: &Bytes) -> Result<Filed, FileFailure> {
        Err(Self::missing())
    }

    fn create_directories(&self, _path: &Location) -> Result<Directory, FileFailure> {
        Err(Self::missing())
    }

    fn copy(&self, _from: &Location, _to: &Location) -> Result<Filed, FileFailure> {
        Err(Self::missing())
    }

    fn entries(&self, _directory: &Location) -> Result<Vec<Location>, FileFailure> {
        Err(Self::missing())
    }

    fn canonical(&self, _path: &Location) -> Result<Location, FileFailure> {
        Err(Self::missing())
    }

    fn kind(&self, _path: &Location) -> Kind {
        Kind::Missing
    }

    fn size(&self, _path: &Location) -> Result<Size, FileFailure> {
        Err(Self::missing())
    }

    fn stamps(&self, _path: &Location) -> Result<Stamps, FileFailure> {
        Err(Self::missing())
    }

    fn touched(&self, _path: &Location) -> Result<SystemTime, FileFailure> {
        Err(Self::missing())
    }

    fn retouch(&self, _path: &Location, _at: SystemTime) -> Result<Filed, FileFailure> {
        Err(Self::missing())
    }

    fn remove(&self, _path: &Location) -> Result<Removed, FileFailure> {
        Err(Self::missing())
    }

    fn lock(&self, _path: &Location) -> Result<Locked, LockFailure> {
        Err(LockFailure::Failed(Self::missing()))
    }
}
