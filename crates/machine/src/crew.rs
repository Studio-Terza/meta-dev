use dispatch_ports::{Call, Ran, SystemShell};
use file_ports::{Bytes, Disk, Files, Location, Size, Text};
use store_ports::{Argument, Batch, Cause, Sql, Store, StoreFailure, Value};
use timer_ports::{Elapsed, Wall};

use crate::asked::{Refusal, Written};
use crate::file_of::FileOf;
use crate::state::Answerer;
use crate::statement::{Commit, Statement};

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
    fn fetched(&self, _: Sql, _: Vec<Argument>) -> Result<Vec<Vec<Value>>, StoreFailure> {
        Err(Unstored::unopened())
    }

    fn written<B: Batch>(&self, _: B) -> Result<store_ports::Written, B::Failure> {
        Err(B::Failure::from(Unstored::unopened()))
    }
}

impl<D: Store> Answerer for Crew<D> {
    fn ran(&self, calls: &[Call]) -> Vec<Result<Ran, Refusal>> {
        SystemShell::every(calls).into_iter().map(|ran| ran.map_err(Refusal::from)).collect()
    }

    fn read(&self, file: &Location) -> Result<Bytes, Refusal> {
        Ok(Disk.read(file)?)
    }

    fn read_from(&self, file: &Location, from: Size) -> Result<Bytes, Refusal> {
        Ok(Disk.read_from(file, from)?)
    }

    fn idled(&self, file: &Location) -> Result<Elapsed, Refusal> {
        Ok(Wall::now().since(Wall::from(Disk.touched(file)?)))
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

    fn fetched(&self, statement: &Statement) -> Result<Vec<Vec<Value>>, Refusal> {
        Ok(statement.fetched(&self.0)?)
    }

    fn committed(&self, statements: &[Statement]) -> Result<store_ports::Written, Refusal> {
        Ok(self.0.written(Commit::from(statements.to_vec()))?)
    }
}
