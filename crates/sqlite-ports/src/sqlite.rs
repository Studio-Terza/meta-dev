mod described;
mod failed;
mod ignored;
mod opened;
mod place;

use std::sync::{Arc, Mutex};

use file_ports::{Files, Location};
use invariants::Unpoisoned;
use port_core::{Real, Serve};
use port_derive::Real;
use store_ports::{Batch, Opens, Query, Read, Schema, StoreFailure, Write};

pub use described::Described;
use opened::{Opened, Stamped};
use place::{Filed, Place};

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
}

impl<F> Clone for Sqlite<F> {
    fn clone(&self) -> Sqlite<F> {
        Sqlite { shared: Arc::clone(&self.shared) }
    }
}

impl<F: Files> Sqlite<F> {
    fn placed<S: Schema>(place: Place<F>) -> Sqlite<F> {
        let shared = Shared { place, schema: Stamped::of::<S>(), opened: Mutex::default() };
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
    fn ask(&self, Read(query): Read<Q>) -> Result<Q::Rows, StoreFailure> {
        self.shared.opened(|opened| opened.read(query))
    }
}

impl<F: Files, B: Batch> Serve<Write<B>> for Sqlite<F> {
    fn ask(&self, Write(batch): Write<B>) -> Result<B::Done, B::Failure> {
        self.shared.opened(|opened| opened.transacted(batch))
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
