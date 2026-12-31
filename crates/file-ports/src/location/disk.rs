use std::fs::{self, File};
use std::io::{self, Seek, SeekFrom};
use std::time::SystemTime;

use invariants::Ignoring;

use crate::ignored::Ignored;
use crate::{Bytes, Directory, FileFailure, Filed, Files, Kind, Location, Size, Text};

#[derive(Clone, Copy, Debug, Default)]
pub struct Disk;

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

    fn write(&self, path: &Location, bytes: Bytes) -> Result<Filed, FileFailure> {
        bytes.written(File::create(&path.0)?)?;
        Ok(Filed::at(path))
    }

    fn create_directories(&self, path: &Location) -> Result<Directory, FileFailure> {
        fs::create_dir_all(&path.0)?;
        Ok(Directory::at(path))
    }

    fn entries(&self, directory: &Location) -> Result<Vec<Location>, FileFailure> {
        let entries = fs::read_dir(&directory.0)?.map(|entry| entry.map(|found| Location::from(found.path())));
        Ok(entries.collect::<Result<_, _>>()?)
    }

    fn kind(&self, path: &Location) -> Kind {
        fs::symlink_metadata(&path.0)
            .ignoring(Ignored::Unreadable)
            .map_or(Kind::Missing, |metadata| Kind::from(metadata.file_type()))
    }

    fn touched(&self, path: &Location) -> Result<SystemTime, FileFailure> {
        Ok(fs::metadata(&path.0)?.modified()?)
    }
}
