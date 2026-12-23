use std::mem;
use std::sync::{Arc, Mutex};

use file_ports::{FileFailure, Location, LockFailure, Locked};
use port_core::{Pass, Release, ReleaseReceipt, Released};
use port_derive::Resource;

use crate::Busy;
use invariants::Unpoisoned;

#[derive(Debug, Resource)]
pub struct StoreLock {
    hold: Hold,
}

#[derive(Debug)]
enum Hold {
    File(Locked),
    Memory(Arc<Mutex<Claim>>),
}

#[derive(Debug, Default)]
pub enum Claim {
    #[default]
    Free,
    Taken,
}

#[derive(Debug, thiserror::Error)]
#[error("cannot unlock the store lock file: {0}")]
pub struct Unlock(#[from] FileFailure);

impl StoreLock {
    pub fn filed(
        lock: Location,
        open: impl FnOnce(&Location) -> Result<Locked, LockFailure>,
    ) -> Result<StoreLock, Busy> {
        match open(&lock) {
            Ok(locked) => Ok(StoreLock { hold: Hold::File(locked) }),
            Err(LockFailure::Taken) => Err(Busy::Taken(lock)),
            Err(LockFailure::Failed(source)) => Err(Busy::Unopened { path: lock, source }),
        }
    }

    pub fn claimed(claim: &Arc<Mutex<Claim>>) -> Result<StoreLock, Busy> {
        let previous = mem::replace(&mut *claim.lock().unpoisoned(), Claim::Taken);
        previous.taken(claim)
    }
}

impl Claim {
    fn taken(self, claim: &Arc<Mutex<Claim>>) -> Result<StoreLock, Busy> {
        match self {
            Claim::Free => Ok(StoreLock { hold: Hold::Memory(Arc::clone(claim)) }),
            Claim::Taken => Err(Busy::Claimed),
        }
    }

    fn freed(claim: &Mutex<Claim>, pass: Pass<'_, Released<StoreLock>>) -> ReleaseReceipt {
        *claim.lock().unpoisoned() = Claim::Free;
        pass.released()
    }
}

impl Release for StoreLock {
    type Failure = Unlock;

    fn release(&mut self, pass: Pass<'_, Released<StoreLock>>) -> Result<ReleaseReceipt, Unlock> {
        match &self.hold {
            Hold::File(locked) => locked.unlock().map(|_unlocked| pass.released()).map_err(Unlock::from),
            Hold::Memory(claim) => Ok(Claim::freed(claim, pass)),
        }
    }
}
