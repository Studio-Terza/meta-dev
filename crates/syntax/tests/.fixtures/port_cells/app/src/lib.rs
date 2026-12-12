mod ports;

use std::cell::{Cell, RefCell as Shared};
use std::collections::BTreeMap;

pub struct Tape {
    read: Cell<usize>,
    asked: Shared<Vec<u8>>,
    seen: core::cell::OnceCell<u8>,
    kept: BTreeMap<u8, u8>,
}

mod sheet {
    pub mod cell {
        pub struct Address(pub u8);
    }
}

pub struct Cursor {
    cell: u8,
    at: sheet::cell::Address,
    held: sheets::cell::Address,
}
