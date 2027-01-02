use std::fs::{self, File};
use std::io::{self, Seek, SeekFrom};
use std::time::SystemTime;

use crate::{Bytes, Directory, FileFailure, Filed, Files, Kind, Location, Size, Text};

#[derive(Clone, Copy, Debug, Default)]
pub struct Disk;

impl Disk {
    fn past(path: &Location, position: Size) -> io::Result<Bytes> {
        let mut file = File::open(&path.0)?;
        file.seek(SeekFrom::from(position))?;
        let mut bytes = Vec::new();
        io::copy(&mut file, &mut bytes)?;
        Ok(Bytes::new(bytes))
    }
}

impl Files for Disk {
    fn read(&self, path: &Location) -> Result<Bytes, FileFailure> {
        fs::read(&path.0).map(Bytes::new).map_err(FileFailure::at(path))
    }

    fn read_text(&self, path: &Location) -> Result<Text, FileFailure> {
        fs::read_to_string(&path.0).map(Text::new).map_err(FileFailure::at(path))
    }

    fn read_from(&self, path: &Location, position: Size) -> Result<Bytes, FileFailure> {
        Disk::past(path, position).map_err(FileFailure::at(path))
    }

    fn write(&self, path: &Location, bytes: Bytes) -> Result<Filed, FileFailure> {
        let written = File::create(&path.0).and_then(|file| bytes.written(file));
        written.map(|_file| Filed::at(path)).map_err(FileFailure::at(path))
    }

    fn create_directories(&self, path: &Location) -> Result<Directory, FileFailure> {
        fs::create_dir_all(&path.0).map(|()| Directory::at(path)).map_err(FileFailure::at(path))
    }

    fn entries(&self, directory: &Location) -> Result<Vec<Location>, FileFailure> {
        let entries = fs::read_dir(&directory.0).and_then(Iterator::collect::<io::Result<Vec<fs::DirEntry>>>);
        let found = entries.map_err(FileFailure::at(directory))?;
        Ok(found.iter().map(|entry| Location::from(entry.path())).collect())
    }

    fn kind(&self, path: &Location) -> Result<Kind, FileFailure> {
        let found = fs::symlink_metadata(&path.0).map_err(FileFailure::at(path))?;
        Ok(Kind::from(found.file_type()))
    }

    fn touched(&self, path: &Location) -> Result<Option<SystemTime>, FileFailure> {
        let held = fs::exists(&path.0).map_err(FileFailure::at(path))?;
        let touched = held.then(|| fs::metadata(&path.0).and_then(|found| found.modified()));
        touched.transpose().map_err(FileFailure::at(path))
    }
}
