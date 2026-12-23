use file_ports::{FileFailure, Location};
use tempfile::TempDir;

#[derive(Debug)]
pub struct Scratch(TempDir);

impl Scratch {
    pub fn made() -> Result<Scratch, FileFailure> {
        Ok(Scratch(TempDir::new()?))
    }

    #[must_use]
    pub fn root(&self) -> Location {
        Location::from(self.0.path())
    }
}
