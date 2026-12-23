use std::collections::BTreeMap;
use std::io;

use crate::{
    Bytes, Directory, FileFailure, Filed, Files, Kind, Location, LockFailure, Locked, Moment, Removed, Size, Stamps,
    Text, Trailing,
};

#[derive(Clone, Debug, Default)]
pub struct Held(BTreeMap<Location, Text>);

impl Held {
    fn missing() -> FileFailure {
        FileFailure::from(io::ErrorKind::NotFound)
    }
}

impl From<BTreeMap<Location, Text>> for Held {
    fn from(texts: BTreeMap<Location, Text>) -> Held {
        Held(texts)
    }
}

impl Files for Held {
    fn read(&self, path: &Location) -> Result<Bytes, FileFailure> {
        self.0.get(path).map(Bytes::from).ok_or_else(Self::missing)
    }

    fn read_text(&self, path: &Location) -> Result<Text, FileFailure> {
        self.0.get(path).cloned().ok_or_else(Self::missing)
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

    fn kind(&self, path: &Location) -> Kind {
        self.0.get(path).map_or(Kind::Missing, |_text| Kind::File)
    }

    fn size(&self, _path: &Location) -> Result<Size, FileFailure> {
        Err(Self::missing())
    }

    fn stamps(&self, _path: &Location) -> Result<Stamps, FileFailure> {
        Err(Self::missing())
    }

    fn retouch(&self, _path: &Location, _at: Moment) -> Result<Filed, FileFailure> {
        Err(Self::missing())
    }

    fn remove(&self, _path: &Location) -> Result<Removed, FileFailure> {
        Err(Self::missing())
    }

    fn lock(&self, _path: &Location) -> Result<Locked, LockFailure> {
        Err(LockFailure::Failed(Self::missing()))
    }
}
