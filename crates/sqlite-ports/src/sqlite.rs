mod described;
mod failed;
mod ignored;
mod opened;
mod place;

use std::sync::{Arc, Mutex};

use file_ports::{Files, Location};

use port_core::{Pass, Real};

pub use described::Described;

use invariants::Unpoisoned;
use opened::{Opened, Stamped};
use place::{Filed, Place};
use store_ports::{Batch, Busy, Claim, Opens, Query, Schema, StoreFailure, StoreFiller, StoreLock, store_ops};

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

impl<F: Files> StoreFiller for Sqlite<F> {
    fn read<Q: Query>(&self, _pass: Pass<'_, Q>, query: Q) -> Result<Q::Rows, StoreFailure> {
        self.shared.opened(|opened| opened.read(query))
    }

    fn write<Q: Batch>(&self, _pass: Pass<'_, Q>, batch: Q) -> Result<Q::Done, Q::Failure> {
        self.shared.opened(|opened| opened.transacted(batch))
    }

    fn lock(&self, _pass: Pass<'_, store_ops::Lock>) -> Result<StoreLock, Busy> {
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
