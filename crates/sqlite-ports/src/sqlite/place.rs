use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use file_ports::{Files, Location, LockFailure, Naming, Renaming};
use invariants::Ignoring;
use timer_ports::Wall;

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

#[derive(Clone, Copy, Debug)]
struct Unused {
    before: SystemTime,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Age {
    Fresh,
    Stale,
}

impl<F: Files> Place<F> {
    const LOCK: &'static str = "lock";

    pub(super) fn opened(&self, schema: Stamped) -> Result<Opened, StoreFailure> {
        match self {
            Place::File(filed) => {
                filed.pruned(Unused::since(SystemTime::from(Wall::now())));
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
    const BESIDE: [&'static str; 3] = ["-wal", "-shm", ".lock"];

    pub(super) fn new(named: Location, schema: Stamped, files: F) -> Filed<F> {
        let shelf = named.renamed(Renaming::Extension(""));
        let own = schema.shelved(&shelf);
        let store = own.join(named.name(Naming::Whole).unwrap_or_default());
        Filed { named, shelf, own, store, files }
    }

    fn pruned(&self, unused: Unused) {
        let others = self.listed(&self.shelf).into_iter().filter(|other| *other != self.own);
        let unshelved = self.beside();
        let beside = match unused.aged(&self.files, &unshelved) {
            Age::Stale => unshelved,
            Age::Fresh => Vec::new(),
        };
        let stale = others.filter(|other| unused.aged(&self.files, &self.listed(other)) == Age::Stale).chain(beside);
        let _pruned: usize = stale
            .map(|gone| self.files.remove(&gone).ignoring(Ignored::Unpruned).map_or_default(|_removed| ()))
            .count();
    }

    fn listed(&self, folder: &Location) -> Vec<Location> {
        self.files.entries(folder).ignoring(Ignored::Unshelved).unwrap_or_default()
    }

    fn beside(&self) -> Vec<Location> {
        let siblings = Self::BESIDE.iter().map(|suffix| self.named.renamed(Renaming::Suffix(suffix)));
        [self.named.clone()].into_iter().chain(siblings).collect()
    }
}

impl Unused {
    const FOR: Duration = Duration::from_hours(24);

    fn since(now: SystemTime) -> Unused {
        Unused { before: now.checked_sub(Unused::FOR).unwrap_or(SystemTime::UNIX_EPOCH) }
    }

    fn aged(self, disk: &impl Files, files: &[Location]) -> Age {
        let touched = files.iter().filter_map(|file| disk.touched(file).ignoring(Ignored::Unshelved));
        match touched.max() {
            Some(last) if last <= self.before => Age::Stale,
            Some(_) | None => Age::Fresh,
        }
    }
}
