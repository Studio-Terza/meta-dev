use std::sync::{Arc, Mutex};

use file_ports::{Files, Location, LockFailure, Naming, Renaming};

use super::opened::{Opened, Stamped};

use store_ports::{Busy, Claim, StoreFailure, StoreLock};

#[derive(Debug)]
pub(super) enum Place<F> {
    File(Filed<F>),
    Memory,
}

#[derive(Debug)]
pub(super) struct Filed<F> {
    own: Location,
    store: Location,
    files: F,
}

impl<F: Files> Place<F> {
    const LOCK: &'static str = "lock";

    pub(super) fn opened(&self, schema: Stamped) -> Result<Opened, StoreFailure> {
        match self {
            Place::File(filed) => {
                filed.files.create_directories(&filed.own).map_err(StoreFailure::Directory)?;
                Opened::filed(&filed.store, schema)
            }
            Place::Memory => Opened::fresh(schema),
        }
    }

    pub(super) fn locked(&self, claim: &Arc<Mutex<Claim>>) -> Result<StoreLock, Busy> {
        match self {
            Place::File(filed) => StoreLock::filed(filed.store.renamed(Renaming::AddedExtension(Self::LOCK)), |path| {
                let folder = path.parent().map(|parent| filed.files.create_directories(&parent)).transpose();
                folder.map_err(LockFailure::from).and_then(|_created| filed.files.lock(path))
            }),
            Place::Memory => StoreLock::claimed(claim),
        }
    }
}

impl<F: Files> Filed<F> {
    pub(super) fn new(named: &Location, schema: Stamped, files: F) -> Filed<F> {
        let own = schema.shelved(&named.renamed(Renaming::Extension("")));
        let store = own.join(named.name(Naming::Whole).unwrap_or_default());
        Filed { own, store, files }
    }
}
