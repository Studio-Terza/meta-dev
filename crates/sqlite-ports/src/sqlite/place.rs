use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use file_ports::{Disk, Files, LockFailure};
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
    named: PathBuf,
    shelf: PathBuf,
    own: PathBuf,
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
            Place::File(filed) => StoreLock::filed(filed.store().with_added_extension(Self::LOCK), |path| {
                let folder = path.parent().map(|parent| Disk.create_directories(parent)).transpose();
                folder.map_err(LockFailure::from).and_then(|_created| Disk.lock(path))
            }),
            Place::Memory => StoreLock::claimed(claim),
        }
    }
}

impl Filed {
    const BESIDE: [&'static str; 3] = ["-wal", "-shm", ".lock"];

    pub(super) fn new(named: PathBuf, schema: Stamped) -> Filed {
        let shelf = named.with_extension("");
        let own = shelf.join(schema.to_string());
        Filed { named, shelf, own }
    }

    fn store(&self) -> PathBuf {
        self.own.join(self.named.file_name().unwrap_or_default())
    }

    fn pruned(&self, unused: Unused) {
        let others = Filed::listed(&self.shelf).into_iter().filter(|other| *other != self.own);
        others
            .filter(|other| unused.stale(Filed::listed(other)).is_some())
            .chain(unused.stale(self.beside()).into_iter().flatten())
            .for_each(|stale| Disk.remove(&stale).ignoring(Ignored::Unpruned).map_or_default(|_removed| ()));
    }

    fn listed(folder: &Path) -> Vec<PathBuf> {
        Disk.entries(folder).ignoring(Ignored::Unshelved).unwrap_or_default()
    }

    fn beside(&self) -> Vec<PathBuf> {
        let siblings = Filed::BESIDE.iter().map(|suffix| {
            let mut sibling = self.named.clone().into_os_string();
            sibling.push(suffix);
            PathBuf::from(sibling)
        });
        [self.named.clone()].into_iter().chain(siblings).collect()
    }
}

impl Unused {
    const FOR: Duration = Duration::from_hours(24);

    fn since(now: SystemTime) -> Unused {
        Unused { before: now.checked_sub(Unused::FOR).unwrap_or(SystemTime::UNIX_EPOCH) }
    }

    fn stale(self, files: Vec<PathBuf>) -> Option<Vec<PathBuf>> {
        let touched = files.iter().filter_map(|file| Disk.touched(file).ignoring(Ignored::Unshelved));
        let last = touched.max()?;
        self.before.duration_since(last).map(|_unused| files).ignoring(Ignored::Touched)
    }
}
