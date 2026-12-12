mod described;
mod failed;
mod ignored;
mod opened;
mod place;

use std::sync::{Arc, Mutex};

use file_ports::{Files, Location};

use port_core::{Pass, Real, Serve};
use port_derive::Real;

pub use described::Described;

use invariants::Unpoisoned;
use opened::{Opened, Stamped};
use place::{Filed, Place};
use store_ports::{Batch, Busy, Claim, Lock, Opens, Query, Read, Schema, StoreFailure, StoreLock, Write};

#[derive(Debug)]
pub struct Sqlite<F> {
    shared: Arc<Shared<F>>,
}

#[derive(Real, Clone, Copy, Debug)]
pub struct SqliteOpener<F> {
    files: F,
}

#[must_use]
#[derive(Debug)]
struct Shared<F> {
    place: Place<F>,
    schema: Stamped,
    opened: Mutex<Option<Opened>>,
    claim: Arc<Mutex<Claim>>,
}

impl<F> Clone for Sqlite<F> {
    fn clone(&self) -> Sqlite<F> {
        Sqlite { shared: Arc::clone(&self.shared) }
    }
}

impl<F: Files> Sqlite<F> {
    fn placed<S: Schema>(place: Place<F>) -> Sqlite<F> {
        let shared = Shared { place, schema: Stamped::of::<S>(), opened: Mutex::default(), claim: Arc::default() };
        Sqlite { shared: Arc::new(shared) }
    }
}

impl<F: Files + Real> SqliteOpener<F> {
    pub fn new(files: F) -> SqliteOpener<F> {
        SqliteOpener { files }
    }
}

impl<F: Files> Shared<F> {
    fn opened<T, Failure: From<StoreFailure>>(
        &self,
        body: impl FnOnce(&mut Opened) -> Result<T, Failure>,
    ) -> Result<T, Failure> {
        let mut slot = self.opened.lock().unpoisoned();
        let opened = slot.take().map_or_else(|| self.place.opened(self.schema), Ok)?;
        body(slot.insert(opened))
    }
}

impl<F: Files, Q: Query> Serve<Read<Q>> for Sqlite<F> {
    fn served(&self, _pass: Pass<'_, Read<Q>>, Read(query): Read<Q>) -> Result<Q::Rows, StoreFailure> {
        self.shared.opened(|opened| opened.read(query))
    }
}

impl<F: Files, B: Batch> Serve<Write<B>> for Sqlite<F> {
    fn served(&self, _pass: Pass<'_, Write<B>>, Write(batch): Write<B>) -> Result<B::Done, B::Failure> {
        self.shared.opened(|opened| opened.transacted(batch))
    }
}

impl<F: Files> Serve<Lock> for Sqlite<F> {
    fn served(&self, _pass: Pass<'_, Lock>, _: Lock) -> Result<StoreLock, Busy> {
        self.shared.place.locked(&self.shared.claim)
    }
}

impl<F: Files + Clone> Opens for SqliteOpener<F> {
    type Store = Sqlite<F>;

    fn file<S: Schema>(&self, path: Location) -> Sqlite<F> {
        Sqlite::placed::<S>(Place::File(Filed::new(path, Stamped::of::<S>(), self.files.clone())))
    }

    fn in_memory<S: Schema>(&self) -> Sqlite<F> {
        Sqlite::placed::<S>(Place::Memory)
    }
}
