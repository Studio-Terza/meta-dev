use std::io::Write;

use file_ports::{FileFailure, Location, Naming, Text};
use invariants::Ignoring;
use newtype::Wrapping;
use number_ports::Count;
use tempfile::{Builder, NamedTempFile, TempDir};

#[derive(thiserror::Error, Debug)]
enum Ignored {
    #[error("a folder that already stands needs no making, and one that cannot be made fails the file put in it")]
    Standing,
}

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

    pub fn holding(&self, path: &Location, held: &Text) -> Result<Location, FileFailure> {
        let root = self.root();
        let folder = path.parent().unwrap_or_default();
        let folders: Vec<Location> = folder.ancestors().collect();
        let named = folders.iter().rev().filter_map(|below| Some((below.parent()?, below.name(Naming::Whole)?)));
        let _made: Count = Count::of(named.filter_map(|(above, name)| {
            let spelled = name.to_string();
            let mut exact = Builder::new();
            exact.prefix(&spelled).rand_bytes(Count::default().taken());
            exact.tempdir_in(root.join(above)).map(TempDir::keep).ignoring(Ignored::Standing)
        }));
        let at = root.join(path);
        let mut file = NamedTempFile::new_in(root.join(folder))?;
        file.write_all(held.as_ref().as_bytes())?;
        file.persist(&at).map_err(|unmoved| unmoved.error)?;
        Ok(at)
    }
}
