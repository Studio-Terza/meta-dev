use port_derive::Op;
use store_ports::{Batch, Execute, StoreFailure, Written};
use transcript_ports::{Authorship, Read, ReadTo, Record, Unrecognised};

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

    pub fn by(&self, author: Authorship) -> impl Iterator<Item = &Record> {
        self.reach.lifted(self.read.by(author))
    }

    pub fn unrecognised(&self) -> impl Iterator<Item = &Unrecognised> {
        self.reach.lifted(self.read.unrecognised())
    }
}

impl Reach {
    fn lifted<Said: Iterator>(self, said: Said) -> impl Iterator<Item = Said::Item> {
        said.filter(move |_said| self == Reach::Workspace)
    }
}

impl Batch for SessionRecords {
    type Failure = StoreFailure;

    type Done = Written;

    fn written(self, statements: &mut impl Execute) -> Result<Written, StoreFailure> {
        statements.written(self.reach.lifted(self.read.said().into_iter()).chain(self.to.filed(&self.read)))
    }
}
