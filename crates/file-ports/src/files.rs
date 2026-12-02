use std::path::{Path, PathBuf};

use timer_ports::Wall;

use crate::{Bytes, Directory, FileFailure, Filed, Kind, LockFailure, Locked, Offset, Removed, Size, Stamps, Text};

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

    fn touched(&self, path: &Path) -> Result<Wall, FileFailure>;

    fn remove(&self, path: &Path) -> Result<Removed, FileFailure>;

    fn lock(&self, path: &Path) -> Result<Locked, LockFailure>;
}
