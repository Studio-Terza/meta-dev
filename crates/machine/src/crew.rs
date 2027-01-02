use dispatch_ports::{Call, Ran, SystemShell};
use file_ports::{Bytes, Disk, Files, Location, Size, Text};
use store_ports::{Batch, Cause, Query, Store, StoreFailure};
use timer_ports::{Elapsed, Wall};

use crate::asked::{Refusal, Written};
use crate::file_of::FileOf;
use crate::state::Answerer;

#[derive(Debug)]
pub struct Crew<D>(D);

#[derive(Clone, Copy, Debug)]
pub struct Unstored;

impl<D: Store> Crew<D> {
    #[must_use]
    pub fn new(store: D) -> Crew<D> {
        Crew(store)
    }
}

impl Unstored {
    const UNOPENED: &'static str = "no store is open for this run";

    fn unopened() -> StoreFailure {
        StoreFailure::Open(Cause::told(&Unstored::UNOPENED))
    }
}

impl Store for Unstored {
    fn fetched<Q: Query>(&self, _: &Q) -> Result<Q::Rows, StoreFailure> {
        Err(Unstored::unopened())
    }

    fn written<B: Batch>(&self, _: &B) -> Result<store_ports::Written, StoreFailure> {
        Err(Unstored::unopened())
    }
}

impl<D: Store> Answerer for Crew<D> {
    fn ran(&self, calls: &[Call]) -> Result<Vec<Ran>, Refusal> {
        Ok(SystemShell::every(calls)?)
    }

    fn read(&self, file: &Location) -> Result<Bytes, Refusal> {
        Ok(Disk.read(file)?)
    }

    fn read_from(&self, file: &Location, from: Size) -> Result<Bytes, Refusal> {
        Ok(Disk.read_from(file, from)?)
    }

    fn idled(&self, file: &Location) -> Result<Option<Elapsed>, Refusal> {
        Ok(Disk.touched(file)?.map(|touched| Wall::now().since(Wall::from(touched))))
    }

    fn listed<Held>(&self, directory: &Location) -> Result<Vec<FileOf<Held>>, Refusal> {
        Ok(Disk.entries(directory)?.into_iter().map(FileOf::from).collect())
    }

    fn made(&self, directory: &Location) -> Result<Written, Refusal> {
        Disk.create_directories(directory)?;
        Ok(Written)
    }

    fn wrote(&self, file: &Location, text: &Text) -> Result<Written, Refusal> {
        Disk.write(file, Bytes::from(text))?;
        Ok(Written)
    }

    fn fetched<Q: Query>(&self, query: &Q) -> Result<Q::Rows, Refusal> {
        Ok(self.0.fetched(query)?)
    }

    fn committed<B: Batch>(&self, batch: &B) -> Result<store_ports::Written, Refusal> {
        Ok(self.0.written(batch)?)
    }
}
