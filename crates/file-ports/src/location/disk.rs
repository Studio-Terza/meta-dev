use std::fs::{self, File, OpenOptions};
use std::io::{self, Seek, SeekFrom};
use std::time::SystemTime;

use invariants::Ignoring;

use crate::ignored::Ignored;
use crate::{
    Bytes, Directory, FileFailure, Filed, Files, Kind, Location, LockFailure, Locked, Real, Removed, Size, Text,
};

#[derive(Clone, Copy, Debug, Default)]
pub struct Disk;

impl Real for Disk {}

impl Files for Disk {
    fn read(&self, path: &Location) -> Result<Bytes, FileFailure> {
        Ok(Bytes::new(fs::read(&path.0)?))
    }

    fn read_text(&self, path: &Location) -> Result<Text, FileFailure> {
        Ok(Text::new(fs::read_to_string(&path.0)?))
    }

    fn read_from(&self, path: &Location, position: Size) -> Result<Bytes, FileFailure> {
        let mut file = File::open(&path.0)?;
        file.seek(SeekFrom::from(position))?;
        let mut bytes = Vec::new();
        io::copy(&mut file, &mut bytes)?;
        Ok(Bytes::new(bytes))
    }

    fn tail(&self, path: &Location, length: Size) -> Result<Bytes, FileFailure> {
        self.read_from(path, Size::new(fs::metadata(&path.0)?.len()).less(length))
    }

    fn write(&self, path: &Location, bytes: Bytes) -> Result<Filed, FileFailure> {
        bytes.written(File::create(&path.0)?)?;
        Ok(Filed::at(path))
    }

    fn append(&self, path: &Location, bytes: &Bytes) -> Result<Filed, FileFailure> {
        bytes.written(OpenOptions::new().append(true).create(true).open(&path.0)?)?;
        Ok(Filed::at(path))
    }

    fn create_directories(&self, path: &Location) -> Result<Directory, FileFailure> {
        fs::create_dir_all(&path.0)?;
        Ok(Directory::at(path))
    }

    fn copy(&self, from: &Location, to: &Location) -> Result<Filed, FileFailure> {
        fs::copy(&from.0, &to.0)?;
        Ok(Filed::at(to))
    }

    fn entries(&self, directory: &Location) -> Result<Vec<Location>, FileFailure> {
        let entries = fs::read_dir(&directory.0)?.map(|entry| entry.map(|found| Location::from(found.path())));
        Ok(entries.collect::<Result<_, _>>()?)
    }

    fn canonical(&self, path: &Location) -> Result<Location, FileFailure> {
        Ok(Location::from(fs::canonicalize(&path.0)?))
    }

    fn kind(&self, path: &Location) -> Kind {
        fs::symlink_metadata(&path.0)
            .ignoring(Ignored::Unreadable)
            .map_or(Kind::Missing, |metadata| Kind::from(metadata.file_type()))
    }

    fn size(&self, path: &Location) -> Result<Size, FileFailure> {
        Ok(Size::new(fs::symlink_metadata(&path.0)?.len()))
    }

    fn touched(&self, path: &Location) -> Result<SystemTime, FileFailure> {
        Ok(fs::metadata(&path.0)?.modified()?)
    }

    fn retouch(&self, path: &Location, at: SystemTime) -> Result<Filed, FileFailure> {
        File::options().write(true).open(&path.0)?.set_modified(at)?;
        Ok(Filed::at(path))
    }

    fn remove(&self, path: &Location) -> Result<Removed, FileFailure> {
        let removed = match self.kind(path) {
            Kind::Directory => fs::remove_dir_all(&path.0),
            Kind::File | Kind::Link | Kind::Missing => fs::remove_file(&path.0),
        };
        removed?;
        Ok(Removed::at(path))
    }

    fn lock(&self, path: &Location) -> Result<Locked, LockFailure> {
        let opened = OpenOptions::new().create(true).truncate(false).write(true).open(&path.0);
        let file = opened.map_err(FileFailure::from)?;
        file.try_lock()?;
        Ok(Locked::holding(file, path))
    }
}
