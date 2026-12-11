use std::time::SystemTime;

use crate::{
    Bytes, Directory, FileFailure, Filed, Kind, Location, LockFailure, Locked, Removed, Size, Stamps, Text, Trailing,
};

pub trait Files {
    fn read(&self, path: &Location) -> Result<Bytes, FileFailure>;

    fn read_text(&self, path: &Location) -> Result<Text, FileFailure>;

    fn read_from(&self, path: &Location, position: Size) -> Result<Bytes, FileFailure>;

    fn tail(&self, path: &Location, length: Size) -> Result<Trailing, FileFailure>;

    fn write(&self, path: &Location, bytes: Bytes) -> Result<Filed, FileFailure>;

    fn append(&self, path: &Location, bytes: &Bytes) -> Result<Filed, FileFailure>;

    fn create_directories(&self, path: &Location) -> Result<Directory, FileFailure>;

    fn copy(&self, from: &Location, to: &Location) -> Result<Filed, FileFailure>;

    fn entries(&self, directory: &Location) -> Result<Vec<Location>, FileFailure>;

    fn canonical(&self, path: &Location) -> Result<Location, FileFailure>;

    fn kind(&self, path: &Location) -> Kind;

    fn size(&self, path: &Location) -> Result<Size, FileFailure>;

    fn stamps(&self, path: &Location) -> Result<Stamps, FileFailure>;

    fn touched(&self, path: &Location) -> Result<SystemTime, FileFailure>;

    fn retouch(&self, path: &Location, at: SystemTime) -> Result<Filed, FileFailure>;

    fn remove(&self, path: &Location) -> Result<Removed, FileFailure>;

    fn lock(&self, path: &Location) -> Result<Locked, LockFailure>;
}
