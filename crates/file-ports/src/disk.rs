use std::fs::{self, File, OpenOptions};
use std::io::{self, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use invariants::Ignoring;

use crate::ignored::Ignored;
use crate::{
    Bytes, Directory, FileFailure, Filed, Files, Kind, LockFailure, Locked, Removed, Size, Stamps, Text, Trailing,
};

#[derive(Clone, Copy, Debug, Default)]
pub struct Disk;

impl Files for Disk {
    fn read(&self, path: &Path) -> Result<Bytes, FileFailure> {
        Ok(Bytes::new(fs::read(path)?))
    }

    fn read_text(&self, path: &Path) -> Result<Text, FileFailure> {
        Ok(Text::new(fs::read_to_string(path)?))
    }

    fn read_from(&self, path: &Path, position: u64) -> Result<Bytes, FileFailure> {
        let mut file = File::open(path)?;
        file.seek(SeekFrom::Start(position))?;
        let mut bytes = Vec::new();
        io::copy(&mut file, &mut bytes)?;
        Ok(Bytes::new(bytes))
    }

    fn tail(&self, path: &Path, length: u64) -> Result<Trailing, FileFailure> {
        let metadata = fs::metadata(path)?;
        let stamps = Stamps::new(metadata.created()?, metadata.modified()?);
        Ok(Trailing { bytes: self.read_from(path, metadata.len().saturating_sub(length))?, stamps })
    }

    fn write(&self, path: &Path, bytes: Bytes) -> Result<Filed, FileFailure> {
        let filed = Filed::holding(path, &bytes);
        fs::write(path, bytes.read())?;
        Ok(filed)
    }

    fn append(&self, path: &Path, bytes: &Bytes) -> Result<Filed, FileFailure> {
        OpenOptions::new().append(true).create(true).open(path)?.write_all(bytes.read())?;
        Ok(Filed::holding(path, bytes))
    }

    fn create_directories(&self, path: &Path) -> Result<Directory, FileFailure> {
        fs::create_dir_all(path)?;
        Ok(Directory::at(path))
    }

    fn copy(&self, from: &Path, to: &Path) -> Result<Filed, FileFailure> {
        Ok(Filed::sized(to, Size::new(fs::copy(from, to)?)))
    }

    fn entries(&self, directory: &Path) -> Result<Vec<PathBuf>, FileFailure> {
        Ok(fs::read_dir(directory)?.map(|entry| entry.map(|found| found.path())).collect::<Result<_, _>>()?)
    }

    fn canonical(&self, path: &Path) -> Result<PathBuf, FileFailure> {
        Ok(fs::canonicalize(path)?)
    }

    fn kind(&self, path: &Path) -> Kind {
        fs::symlink_metadata(path)
            .ignoring(Ignored::Unreadable)
            .map_or(Kind::Missing, |metadata| Kind::from(metadata.file_type()))
    }

    fn size(&self, path: &Path) -> Result<Size, FileFailure> {
        Ok(Size::new(fs::symlink_metadata(path)?.len()))
    }

    fn stamps(&self, path: &Path) -> Result<Stamps, FileFailure> {
        let metadata = fs::metadata(path)?;
        Ok(Stamps::new(metadata.created()?, metadata.modified()?))
    }

    fn touched(&self, path: &Path) -> Result<SystemTime, FileFailure> {
        Ok(fs::metadata(path)?.modified()?)
    }

    fn remove(&self, path: &Path) -> Result<Removed, FileFailure> {
        let removed = match self.kind(path) {
            Kind::Directory => fs::remove_dir_all(path),
            Kind::File | Kind::Link | Kind::Missing => fs::remove_file(path),
        };
        removed?;
        Ok(Removed::at(path))
    }

    fn lock(&self, path: &Path) -> Result<Locked, LockFailure> {
        let opened = OpenOptions::new().create(true).truncate(false).write(true).open(path);
        let file = opened.map_err(FileFailure::from)?;
        file.try_lock()?;
        Ok(Locked::holding(file, path))
    }
}
