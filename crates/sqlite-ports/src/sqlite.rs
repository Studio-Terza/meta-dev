mod described;
mod failed;
mod opened;
mod place;

use std::cell::RefCell;

pub use described::Described;
use file_ports::Location;
use opened::{Opened, Stamped};
use place::Filed;
use store_ports::{Batch, Query, Schema, Store, StoreFailure, Written};

#[must_use]
#[derive(Debug)]
pub struct Sqlite {
    filed: Filed,
    opened: RefCell<Option<Opened>>,
}

impl Sqlite {
    pub fn file<S: Schema>(path: &Location) -> Sqlite {
        Sqlite { filed: Filed::new(path, Stamped::of::<S>()), opened: RefCell::default() }
    }

    fn opened<T>(&self, body: impl FnOnce(&Opened) -> T) -> Result<T, StoreFailure> {
        let mut slot = self.opened.borrow_mut();
        let opened = slot.take().map_or_else(|| self.filed.opened(), Ok)?;
        Ok(body(slot.insert(opened)))
    }
}

impl Store for Sqlite {
    fn fetched<Q: Query>(&self, query: &Q) -> Result<Q::Rows, StoreFailure> {
        self.opened(|opened| opened.fetched(query))?
    }

    fn written<B: Batch>(&self, batch: &B) -> Result<Written, StoreFailure> {
        self.opened(|opened| opened.transacted(batch))?
    }
}
