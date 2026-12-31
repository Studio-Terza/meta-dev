mod described;
mod failed;
mod opened;
mod place;

use std::cell::RefCell;

pub use described::Described;
use file_ports::Location;
use opened::{Opened, Stamped};
use place::Filed;
use store_ports::{Argument, Batch, Schema, Sql, Store, StoreFailure, Value, Written};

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
    fn fetched(&self, sql: Sql, arguments: Vec<Argument>) -> Result<Vec<Vec<Value>>, StoreFailure> {
        self.opened(|opened| opened.fetched(sql, arguments))
    }

    fn written<B: Batch>(&self, batch: B) -> Result<Written, B::Failure> {
        self.opened(|opened| opened.transacted(batch))
    }
}
