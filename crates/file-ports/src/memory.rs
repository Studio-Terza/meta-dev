use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::sync::Mutex;
use std::time::SystemTime;

use invariants::{Ignoring, Unpoisoned};

use crate::ignored::Ignored;
use crate::{
    Bytes, Directory, FileFailure, Filed, Files, Kind, Location, LockFailure, Locked, Removed, Size, Stamps, Text,
    Trailing,
};

#[derive(Debug, Default)]
pub struct Memory {
    held: Mutex<Held>,
}

#[derive(Debug, Default)]
struct Held {
    files: BTreeMap<Location, Bytes>,
    directories: BTreeSet<Location>,
}

impl Memory {
    #[must_use]
    pub fn holding(files: BTreeMap<Location, Bytes>) -> Memory {
        let held = files.into_iter().fold(Held::default(), |mut held, (path, bytes)| {
            held.put(&path, bytes);
            held
        });
        Memory { held: Mutex::new(held) }
    }

    fn missing() -> FileFailure {
        FileFailure::Missing(io::Error::from(io::ErrorKind::NotFound))
    }

    fn failed(kind: io::ErrorKind) -> FileFailure {
        FileFailure::Failed(io::Error::from(kind))
    }

    fn stamps() -> Stamps {
        Stamps::new(SystemTime::UNIX_EPOCH, SystemTime::UNIX_EPOCH)
    }
}

impl Held {
    fn put(&mut self, path: &Location, bytes: Bytes) {
        let normalized = path.normalized();
        self.directories.extend(normalized.ancestors().skip(1));
        self.files.insert(normalized, bytes);
    }

    fn placed(&mut self, path: &Location, bytes: Bytes) -> Result<Location, FileFailure> {
        let normalized = path.normalized();
        match normalized.parent().map(|parent| self.kind(&parent)) {
            Some(Kind::Directory) => {
                let _replaced = self.files.insert(normalized.clone(), bytes);
                Ok(normalized)
            }
            Some(Kind::File | Kind::Link) => Err(Memory::failed(io::ErrorKind::NotADirectory)),
            Some(Kind::Missing) | None => Err(Memory::missing()),
        }
    }

    fn kind(&self, path: &Location) -> Kind {
        match (self.files.contains_key(path), self.directories.contains(path)) {
            (true, _) => Kind::File,
            (false, true) => Kind::Directory,
            (false, false) => Kind::Missing,
        }
    }
}

impl Files for Memory {
    fn read(&self, path: &Location) -> Result<Bytes, FileFailure> {
        let held = self.held.lock().unpoisoned();
        let normalized = path.normalized();
        match (held.files.get(&normalized), held.kind(&normalized)) {
            (Some(bytes), _) => Ok(bytes.clone()),
            (None, Kind::Directory) => Err(Memory::failed(io::ErrorKind::IsADirectory)),
            (None, Kind::File | Kind::Link | Kind::Missing) => Err(Memory::missing()),
        }
    }

    fn read_text(&self, path: &Location) -> Result<Text, FileFailure> {
        let bytes = self.read(path)?;
        let text = String::from_utf8(bytes.read().to_vec())
            .map_err(|_undecoded| Memory::failed(io::ErrorKind::InvalidData))?;
        Ok(Text::new(text))
    }

    fn read_from(&self, path: &Location, position: u64) -> Result<Bytes, FileFailure> {
        let bytes = self.read(path)?;
        let start = usize::try_from(position).ignoring(Ignored::BeyondRange).unwrap_or(usize::MAX);
        Ok(Bytes::new(bytes.read().get(start..).unwrap_or_default().to_vec()))
    }

    fn tail(&self, path: &Location, length: u64) -> Result<Trailing, FileFailure> {
        let size = Size::from(&self.read(path)?).into_inner();
        Ok(Trailing { bytes: self.read_from(path, size.saturating_sub(length))?, stamps: Memory::stamps() })
    }

    fn write(&self, path: &Location, bytes: Bytes) -> Result<Filed, FileFailure> {
        let filed = Filed::holding(path, &bytes);
        self.held.lock().unpoisoned().placed(path, bytes)?;
        Ok(filed)
    }

    fn append(&self, path: &Location, bytes: &Bytes) -> Result<Filed, FileFailure> {
        let mut held = self.held.lock().unpoisoned();
        let mut whole = held.files.get(&path.normalized()).map_or_default(|before| before.read().to_vec());
        whole.extend_from_slice(bytes.read());
        held.placed(path, Bytes::new(whole))?;
        Ok(Filed::holding(path, bytes))
    }

    fn create_directories(&self, path: &Location) -> Result<Directory, FileFailure> {
        let normalized = path.normalized();
        let mut held = self.held.lock().unpoisoned();
        if let Some(_file) = normalized.ancestors().find(|ancestor| held.files.contains_key(ancestor)) {
            Err(Memory::failed(io::ErrorKind::NotADirectory))
        } else {
            held.directories.extend(normalized.ancestors());
            Ok(Directory::at(path))
        }
    }

    fn copy(&self, from: &Location, to: &Location) -> Result<Filed, FileFailure> {
        let bytes = self.read(from)?;
        self.write(to, bytes)
    }

    fn entries(&self, directory: &Location) -> Result<Vec<Location>, FileFailure> {
        let held = self.held.lock().unpoisoned();
        let normalized = directory.normalized();
        let Kind::Directory = held.kind(&normalized) else {
            return Err(Memory::missing());
        };
        let children =
            held.files.keys().chain(&held.directories).filter(|path| path.parent().as_ref() == Some(&normalized));
        Ok(children.cloned().collect::<BTreeSet<Location>>().into_iter().collect())
    }

    fn canonical(&self, path: &Location) -> Result<Location, FileFailure> {
        let normalized = path.normalized();
        let kind = self.held.lock().unpoisoned().kind(&normalized);
        match kind {
            Kind::Missing => Err(Memory::missing()),
            Kind::File | Kind::Directory | Kind::Link => Ok(normalized),
        }
    }

    fn kind(&self, path: &Location) -> Kind {
        self.held.lock().unpoisoned().kind(&path.normalized())
    }

    fn size(&self, path: &Location) -> Result<Size, FileFailure> {
        Ok(Size::from(&self.read(path)?))
    }

    fn stamps(&self, path: &Location) -> Result<Stamps, FileFailure> {
        self.read(path).map(|_bytes| Memory::stamps())
    }

    fn touched(&self, path: &Location) -> Result<SystemTime, FileFailure> {
        self.read(path).map(|_bytes| SystemTime::UNIX_EPOCH)
    }

    fn remove(&self, path: &Location) -> Result<Removed, FileFailure> {
        let normalized = path.normalized();
        let mut held = self.held.lock().unpoisoned();
        let removed = held.files.remove(&normalized).is_some() || held.directories.remove(&normalized);
        held.files.retain(|kept, _| kept.under(&normalized).is_none());
        held.directories.retain(|kept| kept.under(&normalized).is_none());
        removed.then(|| Removed::at(path)).ok_or_else(Memory::missing)
    }

    fn lock(&self, path: &Location) -> Result<Locked, LockFailure> {
        Ok(Locked::remembered(path))
    }
}
