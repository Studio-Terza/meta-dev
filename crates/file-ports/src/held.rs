use std::collections::{BTreeMap, BTreeSet};
use std::io;

use invariants::Ignoring;

use crate::ignored::Ignored;
use crate::{
    Bytes, Directory, FileFailure, Filed, Files, Kind, Location, LockFailure, Locked, Moment, Part, Removed, Size,
    Stamps, Text, Trailing,
};

#[derive(Clone, Debug, Default)]
pub struct Held(BTreeMap<Location, Text>);

impl Held {
    fn missing() -> FileFailure {
        FileFailure::from(io::ErrorKind::NotFound)
    }

    fn within(&self, directory: &Location) -> Option<Vec<Location>> {
        let base = directory.normalized();
        let inside = self.0.keys().filter_map(|path| path.strip_prefix(&base).ignoring(Ignored::Apart));
        let first = inside.filter_map(|below| match below.components().next()? {
            Part::Named(name) => Some(directory.join(name)),
            Part::Root | Part::Current | Part::Up => None,
        });
        let once: BTreeSet<Location> = first.collect();
        once.first().is_some().then(|| once.iter().cloned().collect())
    }
}

impl From<BTreeMap<Location, Text>> for Held {
    fn from(texts: BTreeMap<Location, Text>) -> Held {
        Held(texts.into_iter().map(|(path, text)| (path.normalized(), text)).collect())
    }
}

impl Files for Held {
    fn read(&self, path: &Location) -> Result<Bytes, FileFailure> {
        self.0.get(&path.normalized()).map(Bytes::from).ok_or_else(Self::missing)
    }

    fn read_text(&self, path: &Location) -> Result<Text, FileFailure> {
        self.0.get(&path.normalized()).cloned().ok_or_else(Self::missing)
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

    fn entries(&self, directory: &Location) -> Result<Vec<Location>, FileFailure> {
        self.within(directory).ok_or_else(Self::missing)
    }

    fn canonical(&self, path: &Location) -> Result<Location, FileFailure> {
        match self.kind(path) {
            Kind::File | Kind::Directory | Kind::Link => Ok(path.normalized()),
            Kind::Missing => Err(Self::missing()),
        }
    }

    fn kind(&self, path: &Location) -> Kind {
        let within = self.within(path).map_or(Kind::Missing, |_inside| Kind::Directory);
        self.0.get(&path.normalized()).map_or(within, |_text| Kind::File)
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
