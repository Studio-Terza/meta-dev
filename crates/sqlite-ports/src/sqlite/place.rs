use std::sync::{Arc, Mutex};

use file_ports::{Files, Location, LockFailure, Naming, Renaming, Text};
use invariants::Ignoring;
use timer_ports::{Due, Timeout, Wall};

use super::ignored::Ignored;
use super::opened::{Opened, Stamped};

use store_ports::{Busy, Claim, StoreFailure, StoreLock};

#[derive(Debug)]
pub(super) enum Place<F> {
    File(Filed<F>),
    Memory,
}

#[derive(Debug)]
pub(super) struct Filed<F> {
    named: Location,
    shelf: Location,
    own: Location,
    store: Location,
    files: F,
}

impl<F: Files> Place<F> {
    pub(super) fn opened(&self, schema: Stamped) -> Result<Opened, StoreFailure> {
        match self {
            Place::File(filed) => {
                filed.pruned(Wall::now());
                filed.files.create_directories(&filed.own).map_err(StoreFailure::Directory)?;
                Opened::filed(&filed.store, schema)
            }
            Place::Memory => Opened::fresh(schema),
        }
    }

    pub(super) fn locked(&self, claim: &Arc<Mutex<Claim>>) -> Result<StoreLock, Busy> {
        match self {
            Place::File(filed) => {
                let lock = filed.store.renamed(&Renaming::AddedExtension(Text::from("lock")));
                StoreLock::filed(lock, |path| {
                    let folder = path.parent().map(|parent| filed.files.create_directories(&parent)).transpose();
                    folder.map_err(LockFailure::from).and_then(|_created| filed.files.lock(path))
                })
            }
            Place::Memory => StoreLock::claimed(claim),
        }
    }
}

impl<F: Files> Filed<F> {
    pub(super) fn new(named: Location, schema: Stamped, files: F) -> Filed<F> {
        let shelf = named.renamed(&Renaming::Extension(Text::default()));
        let own = schema.shelved(&shelf);
        let store = own.join(named.name(Naming::Whole).unwrap_or_default());
        Filed { named, shelf, own, store, files }
    }

    fn pruned(&self, now: Wall) {
        let others = self.listed(&self.shelf).into_iter().filter(|other| *other != self.own);
        let siblings =
            ["-wal", "-shm", ".lock"].map(|suffix| self.named.renamed(&Renaming::Suffix(Text::from(suffix))));
        let unshelved: Vec<Location> = [self.named.clone()].into_iter().chain(siblings).collect();
        let beside = match self.unused(&unshelved, now) {
            Due::Passed => unshelved,
            Due::Pending => Vec::new(),
        };
        let stale = others.filter(|other| self.unused(&self.listed(other), now) == Due::Passed).chain(beside);
        let _pruned: usize = stale
            .map(|gone| self.files.remove(&gone).ignoring(Ignored::Unpruned).map_or_default(|_removed| ()))
            .count();
    }

    fn listed(&self, folder: &Location) -> Vec<Location> {
        self.files.entries(folder).ignoring(Ignored::Unshelved).unwrap_or_default()
    }

    fn unused(&self, files: &[Location], now: Wall) -> Due {
        let stamps = files.iter().filter_map(|file| self.files.stamps(file).ignoring(Ignored::Unshelved));
        let last = stamps.map(|stamped| Wall::from(stamped.touched)).max();
        last.map_or(Due::Pending, |touched| Due::within(now.since(touched), Timeout::new(24 * 60 * 60)))
    }
}
