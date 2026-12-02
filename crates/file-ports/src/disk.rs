use std::fs::{self, File, OpenOptions};
use std::io::{self, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};

use invariants::Ignoring;
use port_core::Real;

use crate::ignored::Ignored;
use timer_ports::Wall;

use crate::{Bytes, Directory, FileFailure, Filed, Files, Kind, Offset, Size, Stamps, Text};

#[derive(Real, Clone, Copy, Debug, Default)]
pub struct Disk;

impl Files for Disk {
    fn read(&self, path: &Path) -> Result<Bytes, FileFailure> {
        Ok(Bytes::new(fs::read(path)?))
    }

    fn read_text(&self, path: &Path) -> Result<Text, FileFailure> {
        Ok(Text::new(fs::read_to_string(path)?))
    }

    fn read_from(&self, path: &Path, offset: Offset) -> Result<Bytes, FileFailure> {
        let mut file = File::open(path)?;
        file.seek(SeekFrom::Start(offset.position()))?;
        let mut bytes = Vec::new();
        io::copy(&mut file, &mut bytes)?;
        Ok(Bytes::new(bytes))
    }

    fn write(&self, path: &Path, bytes: Bytes) -> Result<Filed, FileFailure> {
        let filed = Filed::holding(path, &bytes);
        fs::write(path, bytes)?;
        Ok(filed)
    }

    fn append(&self, path: &Path, bytes: &Bytes) -> Result<Filed, FileFailure> {
        OpenOptions::new().append(true).create(true).open(path)?.write_all(bytes.as_ref())?;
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
        Ok(Stamps::new(Wall::from(metadata.created()?), Wall::from(metadata.modified()?)))
    }
}
