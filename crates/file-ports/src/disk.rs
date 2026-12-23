use std::fs::{self, File, OpenOptions};
use std::io::{self, Seek, Write};

use invariants::Ignoring;

use crate::ignored::Ignored;
use crate::locked::Lock;
use crate::{
    Bytes, Directory, FileFailure, Filed, Files, Kind, Location, LockFailure, Locked, Moment, Real, Removed, Size,
    Stamps, Text, Trailing,
};

#[derive(Clone, Copy, Debug, Default)]
pub struct Disk;

#[derive(Clone, Copy, Debug)]
enum Opening {
    Appending,
    Touching,
    Locking,
}

impl Real for Disk {}

impl From<Opening> for OpenOptions {
    fn from(opening: Opening) -> OpenOptions {
        let mut options = OpenOptions::new();
        let opened = match opening {
            Opening::Appending => options.append(true).create(true),
            Opening::Touching => options.write(true),
            Opening::Locking => options.write(true).create(true).truncate(false),
        };
        opened.clone()
    }
}

impl Files for Disk {
    fn read(&self, path: &Location) -> Result<Bytes, FileFailure> {
        Ok(Bytes::new(fs::read(path)?))
    }

    fn read_text(&self, path: &Location) -> Result<Text, FileFailure> {
        Ok(Text::new(fs::read_to_string(path)?))
    }

    fn read_from(&self, path: &Location, position: Size) -> Result<Bytes, FileFailure> {
        let mut file = File::open(path)?;
        file.seek(position.into())?;
        let mut bytes = Vec::new();
        io::copy(&mut file, &mut bytes)?;
        Ok(Bytes::new(bytes))
    }

    fn tail(&self, path: &Location, length: Size) -> Result<Trailing, FileFailure> {
        let stamps = self.stamps(path)?;
        let from = Size::new(fs::metadata(path)?.len()).before(length);
        Ok(Trailing { bytes: self.read_from(path, from)?, stamps })
    }

    fn write(&self, path: &Location, bytes: Bytes) -> Result<Filed, FileFailure> {
        fs::write(path, &bytes)?;
        Ok(Filed::sized(path, Size::from(&bytes)))
    }

    fn append(&self, path: &Location, bytes: &Bytes) -> Result<Filed, FileFailure> {
        OpenOptions::from(Opening::Appending).open(path)?.write_all(bytes.as_ref())?;
        Ok(Filed::sized(path, Size::from(bytes)))
    }

    fn create_directories(&self, path: &Location) -> Result<Directory, FileFailure> {
        fs::create_dir_all(path)?;
        Ok(Directory::at(path))
    }

    fn copy(&self, from: &Location, to: &Location) -> Result<Filed, FileFailure> {
        Ok(Filed::sized(to, Size::new(fs::copy(from, to)?)))
    }

    fn entries(&self, directory: &Location) -> Result<Vec<Location>, FileFailure> {
        let entries = fs::read_dir(directory)?.map(|entry| entry.map(|found| Location::from(found.path())));
        Ok(entries.collect::<Result<_, _>>()?)
    }

    fn canonical(&self, path: &Location) -> Result<Location, FileFailure> {
        Ok(Location::from(fs::canonicalize(path)?))
    }

    fn kind(&self, path: &Location) -> Kind {
        fs::symlink_metadata(path)
            .ignoring(Ignored::Unreadable)
            .map_or(Kind::Missing, |metadata| Kind::from(metadata.file_type()))
    }

    fn size(&self, path: &Location) -> Result<Size, FileFailure> {
        Ok(Size::new(fs::symlink_metadata(path)?.len()))
    }

    fn stamps(&self, path: &Location) -> Result<Stamps, FileFailure> {
        let metadata = fs::metadata(path)?;
        Ok(Stamps { born: metadata.created()?.into(), touched: metadata.modified()?.into() })
    }

    fn retouch(&self, path: &Location, at: Moment) -> Result<Filed, FileFailure> {
        let file = OpenOptions::from(Opening::Touching).open(path)?;
        file.set_modified(at.into())?;
        Ok(Filed::sized(path, Size::new(file.metadata()?.len())))
    }

    fn remove(&self, path: &Location) -> Result<Removed, FileFailure> {
        let removed = match self.kind(path) {
            Kind::Directory => fs::remove_dir_all(path),
            Kind::File | Kind::Link | Kind::Missing => fs::remove_file(path),
        };
        removed?;
        Ok(Removed::at(path))
    }

    fn lock(&self, path: &Location) -> Result<Locked, LockFailure> {
        let file = OpenOptions::from(Opening::Locking).open(path).map_err(FileFailure::from)?;
        file.try_lock()?;
        Ok(Locked::holding(Lock::from(file), path))
    }
}
