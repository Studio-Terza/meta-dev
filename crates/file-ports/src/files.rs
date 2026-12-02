use std::path::{Path, PathBuf};

use crate::{Bytes, Directory, FileFailure, Filed, Kind, Offset, Size, Stamps, Text};

pub trait Files {
    fn read(&self, path: &Path) -> Result<Bytes, FileFailure>;

    fn read_text(&self, path: &Path) -> Result<Text, FileFailure>;

    fn read_from(&self, path: &Path, offset: Offset) -> Result<Bytes, FileFailure>;

    fn write(&self, path: &Path, bytes: Bytes) -> Result<Filed, FileFailure>;

    fn append(&self, path: &Path, bytes: &Bytes) -> Result<Filed, FileFailure>;

    fn create_directories(&self, path: &Path) -> Result<Directory, FileFailure>;

    fn copy(&self, from: &Path, to: &Path) -> Result<Filed, FileFailure>;

    fn entries(&self, directory: &Path) -> Result<Vec<PathBuf>, FileFailure>;

    fn canonical(&self, path: &Path) -> Result<PathBuf, FileFailure>;

    fn kind(&self, path: &Path) -> Kind;

    fn size(&self, path: &Path) -> Result<Size, FileFailure>;

    fn stamps(&self, path: &Path) -> Result<Stamps, FileFailure>;
}

impl<Held: Files + ?Sized> Files for &Held {
    fn read(&self, path: &Path) -> Result<Bytes, FileFailure> {
        Held::read(self, path)
    }

    fn read_text(&self, path: &Path) -> Result<Text, FileFailure> {
        Held::read_text(self, path)
    }

    fn read_from(&self, path: &Path, offset: Offset) -> Result<Bytes, FileFailure> {
        Held::read_from(self, path, offset)
    }

    fn write(&self, path: &Path, bytes: Bytes) -> Result<Filed, FileFailure> {
        Held::write(self, path, bytes)
    }

    fn append(&self, path: &Path, bytes: &Bytes) -> Result<Filed, FileFailure> {
        Held::append(self, path, bytes)
    }

    fn create_directories(&self, path: &Path) -> Result<Directory, FileFailure> {
        Held::create_directories(self, path)
    }

    fn copy(&self, from: &Path, to: &Path) -> Result<Filed, FileFailure> {
        Held::copy(self, from, to)
    }

    fn entries(&self, directory: &Path) -> Result<Vec<PathBuf>, FileFailure> {
        Held::entries(self, directory)
    }

    fn canonical(&self, path: &Path) -> Result<PathBuf, FileFailure> {
        Held::canonical(self, path)
    }

    fn kind(&self, path: &Path) -> Kind {
        Held::kind(self, path)
    }

    fn size(&self, path: &Path) -> Result<Size, FileFailure> {
        Held::size(self, path)
    }

    fn stamps(&self, path: &Path) -> Result<Stamps, FileFailure> {
        Held::stamps(self, path)
    }
}
