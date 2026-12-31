mod described;
mod failed;
mod opened;
mod place;

use std::cell::RefCell;

pub use described::Described;
use file_ports::Location;
use opened::{Opened, Stamped};
use place::Filed;
use store_ports::{Batch, Query, Schema, Store, StoreFailure};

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

    fn opened<T, Failure: From<StoreFailure>>(
        &self,
        body: impl FnOnce(&mut Opened) -> Result<T, Failure>,
    ) -> Result<T, Failure> {
        let mut slot = self.opened.borrow_mut();
        let opened = slot.take().map_or_else(|| self.filed.opened(), Ok)?;
        body(slot.insert(opened))
    }
}

impl Store for Sqlite {
    fn read<Q: Query>(&self, query: Q) -> Result<Q::Rows, StoreFailure> {
        self.opened(|opened| opened.read(query))
    }

    fn written<B: Batch>(&self, batch: B) -> Result<B::Done, B::Failure> {
        self.opened(|opened| opened.transacted(batch))
    }
}
