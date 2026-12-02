use std::collections::BTreeMap;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::Mutex;

use invariants::{Ignoring, Unpoisoned};
use timer_ports::Wall;

use crate::ignored::Ignored;
use crate::{Bytes, Directory, FileFailure, Filed, Files, Kind, Offset, Size, Stamp, Stamps, Text};

#[derive(Debug, Default)]
pub struct Memory {
    held: Mutex<BTreeMap<PathBuf, Held>>,
}

#[derive(Clone, Debug)]
enum Held {
    File { bytes: Bytes, stamps: Stamps },
    Directory { stamps: Stamps },
}

impl Held {
    fn kind(&self) -> Kind {
        match self {
            Held::File { .. } => Kind::File,
            Held::Directory { .. } => Kind::Directory,
        }
    }

    fn stamps(&self) -> Stamps {
        match self {
            Held::File { stamps, .. } | Held::Directory { stamps } => *stamps,
        }
    }

    fn touched(&self, at: Wall) -> Held {
        let stamps = Stamps::new(self.stamps().dated(Stamp::Born), at);
        match self {
            Held::File { bytes, .. } => Held::File { bytes: bytes.clone(), stamps },
            Held::Directory { .. } => Held::Directory { stamps },
        }
    }
}

impl Memory {
    fn normal(path: &Path) -> PathBuf {
        path.components().filter(|component| *component != Component::CurDir).fold(
            PathBuf::new(),
            |built, component| match component {
                Component::ParentDir => built.parent().map(Path::to_path_buf).unwrap_or(built),
                Component::Prefix(_) | Component::RootDir | Component::CurDir | Component::Normal(_) => {
                    built.join(component)
                }
            },
        )
    }

    fn failed(kind: io::ErrorKind) -> FileFailure {
        FileFailure::from(io::Error::from(kind))
    }

    fn kind_in(held: &BTreeMap<PathBuf, Held>, normal: &Path) -> Kind {
        match normal.parent() {
            None => Kind::Directory,
            Some(_parent) => held.get(normal).map_or(Kind::Missing, Held::kind),
        }
    }

    fn found(&self, path: &Path) -> Result<Held, FileFailure> {
        let normal = Memory::normal(path);
        let held = self.held.lock().unpoisoned();
        match normal.parent() {
            None => Ok(Held::Directory { stamps: Stamps::new(Wall::now(), Wall::now()) }),
            Some(_parent) => held.get(&normal).cloned().ok_or_else(|| Memory::failed(io::ErrorKind::NotFound)),
        }
    }

    fn put(&self, path: &Path, made: impl FnOnce(Option<&Bytes>) -> Bytes) -> Result<Size, FileFailure> {
        let normal = Memory::normal(path);
        let mut held = self.held.lock().unpoisoned();
        let parent = normal.parent().ok_or_else(|| Memory::failed(io::ErrorKind::IsADirectory))?;
        match Memory::kind_in(&held, parent) {
            Kind::Directory => Ok(()),
            Kind::Missing => Err(Memory::failed(io::ErrorKind::NotFound)),
            Kind::File | Kind::Link => Err(Memory::failed(io::ErrorKind::NotADirectory)),
        }?;
        let now = Wall::now();
        let (bytes, born) = match held.get(&normal) {
            Some(Held::Directory { .. }) => Err(Memory::failed(io::ErrorKind::IsADirectory)),
            Some(Held::File { bytes, stamps }) => Ok((made(Some(bytes)), stamps.dated(Stamp::Born))),
            None => Ok((made(None), now)),
        }?;
        let size = Size::from(&bytes);
        held.insert(normal, Held::File { bytes, stamps: Stamps::new(born, now) });
        Ok(size)
    }

    pub fn touch(&self, path: &Path, at: Wall) -> Result<Stamps, FileFailure> {
        let normal = Memory::normal(path);
        let mut held = self.held.lock().unpoisoned();
        let entry = held.get_mut(&normal).ok_or_else(|| Memory::failed(io::ErrorKind::NotFound))?;
        *entry = entry.touched(at);
        Ok(entry.stamps())
    }
}

impl Files for Memory {
    fn read(&self, path: &Path) -> Result<Bytes, FileFailure> {
        match self.found(path)? {
            Held::File { bytes, .. } => Ok(bytes),
            Held::Directory { .. } => Err(Memory::failed(io::ErrorKind::IsADirectory)),
        }
    }

    fn read_text(&self, path: &Path) -> Result<Text, FileFailure> {
        let bytes = self.read(path)?;
        let text = String::from_utf8(bytes.as_ref().to_vec());
        Ok(Text::new(text.map_err(|_unreadable| Memory::failed(io::ErrorKind::InvalidData))?))
    }

    fn read_from(&self, path: &Path, offset: Offset) -> Result<Bytes, FileFailure> {
        let skipped = usize::try_from(offset.position()).ignoring(Ignored::BeyondRange).unwrap_or(usize::MAX);
        let bytes = self.read(path)?;
        Ok(Bytes::new(bytes.as_ref().get(skipped..).unwrap_or_default().to_vec()))
    }

    fn write(&self, path: &Path, bytes: Bytes) -> Result<Filed, FileFailure> {
        let filed = Filed::holding(path, &bytes);
        self.put(path, |_kept| bytes)?;
        Ok(filed)
    }

    fn append(&self, path: &Path, bytes: &Bytes) -> Result<Filed, FileFailure> {
        self.put(path, |kept| Bytes::new([kept.map_or(&[][..], AsRef::as_ref), bytes.as_ref()].concat()))?;
        Ok(Filed::holding(path, bytes))
    }

    fn create_directories(&self, path: &Path) -> Result<Directory, FileFailure> {
        let normal = Memory::normal(path);
        let mut held = self.held.lock().unpoisoned();
        let blocking = normal.ancestors().find(|ancestor| Memory::kind_in(&held, ancestor) == Kind::File);
        let directory = Held::Directory { stamps: Stamps::new(Wall::now(), Wall::now()) };
        let made: Vec<(PathBuf, Held)> = normal
            .ancestors()
            .filter(|ancestor| Memory::kind_in(&held, ancestor) == Kind::Missing)
            .map(|ancestor| (ancestor.to_path_buf(), directory.clone()))
            .collect();
        blocking.map_or_else(
            || {
                held.extend(made);
                Ok(Directory::at(path))
            },
            |_file| Err(Memory::failed(io::ErrorKind::NotADirectory)),
        )
    }

    fn copy(&self, from: &Path, to: &Path) -> Result<Filed, FileFailure> {
        let bytes = self.read(from)?;
        let size = self.put(to, |_kept| bytes)?;
        Ok(Filed::sized(to, size))
    }

    fn entries(&self, directory: &Path) -> Result<Vec<PathBuf>, FileFailure> {
        match self.found(directory)? {
            Held::Directory { .. } => Ok(()),
            Held::File { .. } => Err(Memory::failed(io::ErrorKind::NotADirectory)),
        }?;
        let normal = Memory::normal(directory);
        let held = self.held.lock().unpoisoned();
        let named =
            held.keys().filter(|path| path.parent() == Some(normal.as_path())).filter_map(|path| path.file_name());
        Ok(named.map(|name| directory.join(name)).collect())
    }

    fn canonical(&self, path: &Path) -> Result<PathBuf, FileFailure> {
        self.found(path).map(|_held| Memory::normal(path))
    }

    fn kind(&self, path: &Path) -> Kind {
        Memory::kind_in(&self.held.lock().unpoisoned(), &Memory::normal(path))
    }

    fn size(&self, path: &Path) -> Result<Size, FileFailure> {
        Ok(match self.found(path)? {
            Held::File { bytes, .. } => Size::from(&bytes),
            Held::Directory { .. } => Size::new(0),
        })
    }

    fn stamps(&self, path: &Path) -> Result<Stamps, FileFailure> {
        self.found(path).map(|held| held.stamps())
    }
}
