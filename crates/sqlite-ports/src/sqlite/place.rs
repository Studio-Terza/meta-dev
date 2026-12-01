use std::fs::File;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::opened::{Opened, Stamped};

use store_ports::{Busy, Claim, StoreFailure, StoreLock};

#[derive(Debug)]
pub(super) enum Place {
    File(PathBuf),
    Memory,
}

impl Place {
    const LOCK: &'static str = "lock";

    pub(super) fn opened(
        &self,
        prepare: impl FnOnce(&Path) -> io::Result<()>,
        schema: Stamped,
    ) -> Result<Opened, StoreFailure> {
        match self {
            Place::File(path) => {
                Self::filed(path, prepare)?;
                Opened::filed(path, schema)
            }
            Place::Memory => Opened::fresh(schema),
        }
    }

    pub(super) fn locked(
        &self,
        claim: &Arc<Mutex<Claim>>,
        open: impl FnOnce(&Path) -> io::Result<File>,
    ) -> Result<StoreLock, Busy> {
        match self {
            Place::File(path) => StoreLock::filed(path.with_added_extension(Self::LOCK), open),
            Place::Memory => StoreLock::claimed(claim),
        }
    }

    fn filed(path: &Path, prepare: impl FnOnce(&Path) -> io::Result<()>) -> Result<Option<&Path>, StoreFailure> {
        let prepared = path.parent().map(|directory| prepare(directory).map(|()| directory));
        prepared.transpose().map_err(StoreFailure::Directory)
    }
}
