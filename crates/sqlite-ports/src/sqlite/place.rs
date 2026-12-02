use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use file_ports::{Disk, Files, Location, LockFailure, Naming, Renaming};
use invariants::Ignoring;
use timer_ports::Wall;

use super::ignored::Ignored;
use super::opened::{Opened, Stamped};

use store_ports::{Busy, Claim, StoreFailure, StoreLock};

#[derive(Debug)]
pub(super) enum Place {
    File(Filed),
    Memory,
}

#[derive(Debug)]
pub(super) struct Filed {
    named: Location,
    shelf: Location,
    own: Location,
}

#[derive(Clone, Copy, Debug)]
struct Unused {
    before: SystemTime,
}

impl Place {
    const LOCK: &'static str = "lock";

    pub(super) fn opened(&self, schema: Stamped) -> Result<Opened, StoreFailure> {
        match self {
            Place::File(filed) => {
                filed.pruned(Unused::since(SystemTime::from(Wall::now())));
                Disk.create_directories(&filed.own).map_err(StoreFailure::Directory)?;
                Opened::filed(&filed.store(), schema)
            }
            Place::Memory => Opened::fresh(schema),
        }
    }

    pub(super) fn locked(&self, claim: &Arc<Mutex<Claim>>) -> Result<StoreLock, Busy> {
        match self {
            Place::File(filed) => {
                StoreLock::filed(filed.store().renamed(Renaming::AddedExtension(Self::LOCK)), |path| {
                    let folder = path.parent().map(|parent| Disk.create_directories(&parent)).transpose();
                    folder.map_err(LockFailure::from).and_then(|_created| Disk.lock(path))
                })
            }
            Place::Memory => StoreLock::claimed(claim),
        }
    }
}

impl Filed {
    const BESIDE: [&'static str; 3] = ["-wal", "-shm", ".lock"];

    pub(super) fn new(named: Location, schema: Stamped) -> Filed {
        let shelf = named.renamed(Renaming::Extension(""));
        let own = shelf.join(schema.to_string());
        Filed { named, shelf, own }
    }

    fn store(&self) -> Location {
        self.own.join(self.named.name(Naming::Whole).unwrap_or_default())
    }

    fn pruned(&self, unused: Unused) {
        let others = Filed::listed(&self.shelf).into_iter().filter(|other| *other != self.own);
        others
            .filter(|other| unused.stale(Filed::listed(other)).is_some())
            .chain(unused.stale(self.beside()).into_iter().flatten())
            .for_each(|stale| Disk.remove(&stale).ignoring(Ignored::Unpruned).map_or_default(|_removed| ()));
    }

    fn listed(folder: &Location) -> Vec<Location> {
        Disk.entries(folder).ignoring(Ignored::Unshelved).unwrap_or_default()
    }

    fn beside(&self) -> Vec<Location> {
        let siblings = Filed::BESIDE.iter().map(|suffix| self.named.renamed(Renaming::Suffix(suffix)));
        [self.named.clone()].into_iter().chain(siblings).collect()
    }
}

impl Unused {
    const FOR: Duration = Duration::from_hours(24);

    fn since(now: SystemTime) -> Unused {
        Unused { before: now.checked_sub(Unused::FOR).unwrap_or(SystemTime::UNIX_EPOCH) }
    }

    fn stale(self, files: Vec<Location>) -> Option<Vec<Location>> {
        let touched = files.iter().filter_map(|file| Disk.touched(file).ignoring(Ignored::Unshelved));
        let last = touched.max()?;
        self.before.duration_since(last).map(|_unused| files).ignoring(Ignored::Touched)
    }
}
