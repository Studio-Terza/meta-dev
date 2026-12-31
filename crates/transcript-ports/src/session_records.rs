use port_derive::Op;
use store_ports::{Batch, Execute, StoreFailure, Written};

use crate::{Read, ReadTo};

#[derive(Debug, Op)]
pub struct SessionRecords {
    read: Read,
    to: ReadTo,
    reach: Reach,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reach {
    Workspace,
    Foreign,
}

impl SessionRecords {
    #[must_use]
    pub fn new(read: Read, to: ReadTo, reach: Reach) -> SessionRecords {
        SessionRecords { read, to, reach }
    }
}

impl Batch for SessionRecords {
    type Failure = StoreFailure;

    type Done = Written;

    fn written(self, statements: &mut impl Execute) -> Result<Written, StoreFailure> {
        let said = self.read.said().into_iter().filter(|_said| self.reach == Reach::Workspace);
        statements.written(said.chain(self.to.filed(&self.read)))
    }
}
