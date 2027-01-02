use std::time::SystemTime;

use crate::{Bytes, Directory, FileFailure, Filed, Kind, Location, Size, Text};

pub trait Files {
    fn read(&self, path: &Location) -> Result<Bytes, FileFailure>;

    fn read_text(&self, path: &Location) -> Result<Text, FileFailure>;

    fn read_from(&self, path: &Location, position: Size) -> Result<Bytes, FileFailure>;

    fn write(&self, path: &Location, bytes: Bytes) -> Result<Filed, FileFailure>;

    fn create_directories(&self, path: &Location) -> Result<Directory, FileFailure>;

    fn entries(&self, directory: &Location) -> Result<Vec<Location>, FileFailure>;

    fn kind(&self, path: &Location) -> Result<Kind, FileFailure>;

    fn touched(&self, path: &Location) -> Result<Option<SystemTime>, FileFailure>;
}
