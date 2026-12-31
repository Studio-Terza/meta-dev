use port_derive::Op;
use store_ports::{Batch, Execute, Statement, StoreFailure, Written};

use crate::{Read, ReadTo};

#[derive(Debug, Op)]
pub struct SessionRecords {
    read: Read,
    to: ReadTo,
}

impl SessionRecords {
    #[must_use]
    pub fn new(read: Read, to: ReadTo) -> SessionRecords {
        SessionRecords { read, to }
    }
}

impl Batch for SessionRecords {
    type Failure = StoreFailure;

    type Done = Written;

    fn written(self, statements: &mut impl Execute) -> Result<Written, StoreFailure> {
        statements.written(self.read.said().into_iter().chain([self.to.prepared()]))
    }
}
