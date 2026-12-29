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

    fn lifted(&self) -> impl Iterator<Item = &Read> {
        [&self.read].into_iter().filter(|_read| self.reach == Reach::Workspace)
    }

    pub fn by(&self, author: Authorship) -> impl Iterator<Item = &Record> {
        self.lifted().flat_map(move |read| read.by(author))
    }

    pub fn unrecognised(&self) -> impl Iterator<Item = &Unrecognised> {
        self.lifted().flat_map(Read::unrecognised)
    }
}

impl Batch for SessionRecords {
    type Failure = StoreFailure;

    type Done = Written;

    fn written(self, statements: &mut impl Execute) -> Result<Written, StoreFailure> {
        statements.written(self.lifted().flat_map(Read::said).chain(self.to.filed(&self.read)))
    }
}
