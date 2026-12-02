use file_ports::Location;

use crate::{Schema, StoreFiller};

pub trait Opens {
    type Store: StoreFiller;

    fn file<S: Schema>(&self, path: Location) -> Self::Store;

    fn in_memory<S: Schema>(&self) -> Self::Store;
}
