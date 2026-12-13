use std::fs::{self, File, OpenOptions};
use std::io::{self, Seek, Write};
use std::time::SystemTime;

use invariants::Ignoring;

use crate::ignored::Ignored;
use crate::{
    Bytes, Directory, FileFailure, Filed, Files, Kind, Location, LockFailure, Locked, Real, Removed, Size, Stamps,
    Text, Trailing,
};

#[derive(Clone, Copy, Debug, Default)]
pub struct Disk;

impl Real for Disk {}

impl Files for Disk {
    fn read(&self, path: &Location) -> Result<Bytes, FileFailure> {
        Ok(Bytes::new(fs::read(path)?))
    }

    fn read_text(&self, path: &Location) -> Result<Text, FileFailure> {
        Ok(Text::new(fs::read_to_string(path)?))
    }

    fn read_from(&self, path: &Location, position: Size) -> Result<Bytes, FileFailure> {
        let mut file = File::open(path)?;
        file.seek(position.sought())?;
        let mut bytes = Vec::new();
        io::copy(&mut file, &mut bytes)?;
        Ok(Bytes::new(bytes))
    }

    fn tail(&self, path: &Location, length: Size) -> Result<Trailing, FileFailure> {
        let metadata = fs::metadata(path)?;
        let stamps = Stamps::new(metadata.created()?, metadata.modified()?);
        let from = Size::new(metadata.len()).before(length);
        Ok(Trailing { bytes: self.read_from(path, from)?, stamps })
    }

    fn write(&self, path: &Location, bytes: Bytes) -> Result<Filed, FileFailure> {
        let filed = Filed::holding(path, &bytes);
        fs::write(path, bytes.read())?;
        Ok(filed)
    }

    fn append(&self, path: &Location, bytes: &Bytes) -> Result<Filed, FileFailure> {
        OpenOptions::new().append(true).create(true).open(path)?.write_all(bytes.read())?;
        Ok(Filed::holding(path, bytes))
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
        Ok(Stamps::new(metadata.created()?, metadata.modified()?))
    }

    fn touched(&self, path: &Location) -> Result<SystemTime, FileFailure> {
        Ok(fs::metadata(path)?.modified()?)
    }

    fn retouch(&self, path: &Location, at: SystemTime) -> Result<Filed, FileFailure> {
        let file = File::options().write(true).open(path)?;
        file.set_modified(at)?;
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
        let opened = OpenOptions::new().create(true).truncate(false).write(true).open(path);
        let file = opened.map_err(FileFailure::from)?;
        file.try_lock()?;
        Ok(Locked::holding(file, path))
    }
}
