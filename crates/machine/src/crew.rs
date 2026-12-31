use std::fmt::Debug;

use dispatch_ports::{Call, DispatchFailure, Fan, Ran};
use file_ports::{Bytes, Files, Location, Size, Text};
use port_core::{Pass, Port, Serve};
use store_ports::{Cause, Read, StoreFailure, Value, Write};
use timer_ports::{Deadline, Due, Now, Timeout, Wall};

use crate::asked::{Refusal, Tailed, Written};
use crate::state::{Answerer, Exhausted, Tape};
use crate::statement::{Commit, Statement};

#[derive(Debug)]
pub struct Crew<'ports, C, G, F, D> {
    clock: &'ports Port<'ports, C>,
    shell: &'ports Port<'ports, G>,
    files: &'ports F,
    store: &'ports Port<'ports, D>,
}

#[derive(Clone, Copy, Debug)]
pub struct Unstored;

impl<'ports, C, G, F: Files, D> Crew<'ports, C, G, F, D> {
    pub fn new(
        clock: &'ports Port<'ports, C>,
        shell: &'ports Port<'ports, G>,
        files: &'ports F,
        store: &'ports Port<'ports, D>,
    ) -> Crew<'ports, C, G, F, D> {
        Crew { clock, shell, files, store }
    }
}

impl Unstored {
    const UNOPENED: &'static str = "no store is open for this run";

    fn unopened() -> StoreFailure {
        StoreFailure::Open(Cause::told(&Unstored::UNOPENED))
    }
}

impl Serve<Read<Statement>> for Unstored {
    fn served(
        &self,
        _pass: Pass<'_, Read<Statement>>,
        _read: Read<Statement>,
    ) -> Result<Vec<Vec<Value>>, StoreFailure> {
        Err(Unstored::unopened())
    }
}

impl Serve<Write<Commit>> for Unstored {
    fn served(
        &self,
        _pass: Pass<'_, Write<Commit>>,
        _write: Write<Commit>,
    ) -> Result<store_ports::Written, StoreFailure> {
        Err(Unstored::unopened())
    }
}

impl<C, G, F, D> Crew<'_, C, G, F, D>
where
    C: Serve<Now>,
{
    pub fn played<E>(&self, run: impl FnOnce(Tape<'_, Self>) -> E) -> E
    where
        Self: Answerer,
    {
        run(Tape::new(self.clock.ask(Now), self))
    }
}

impl From<DispatchFailure> for Refusal {
    fn from(failure: DispatchFailure) -> Refusal {
        match failure {
            DispatchFailure::Spawn(source) => Refusal::said(source),
            DispatchFailure::Collect(_) | DispatchFailure::Unjoined => Refusal::said(failure),
        }
    }
}

impl<C, G, F, D> Answerer for Crew<'_, C, G, F, D>
where
    C: Serve<Now> + Debug,
    G: Serve<Call> + Serve<Fan> + Debug,
    F: Files + Debug,
    D: Serve<Read<Statement>> + Serve<Write<Commit>> + Debug,
{
    fn ran(&self, calls: Vec<Call>, now: &mut Wall) -> Result<Vec<Result<Ran, Refusal>>, Exhausted> {
        let ran = self.shell.ask(Fan::new(calls)).into_iter().map(|ran| ran.map_err(Refusal::from)).collect();
        *now = self.clock.ask(Now);
        Ok(ran)
    }

    fn read(&self, file: &Location) -> Result<Result<Bytes, Refusal>, Exhausted> {
        Ok(self.files.read(file).map_err(Refusal::from))
    }

    fn read_from(&self, file: &Location, from: Size) -> Result<Result<Bytes, Refusal>, Exhausted> {
        Ok(self.files.read_from(file, from).map_err(Refusal::from))
    }

    fn tailed(&self, file: &Location, length: Size, bound: Timeout) -> Result<Result<Tailed, Refusal>, Exhausted> {
        let read = self.files.touched(file).and_then(|at| {
            let (touched, now) = (Wall::from(at), self.clock.ask(Now));
            let bytes = match Deadline::after(touched, bound).due(now) {
                Due::Pending => self.files.tail(file, length),
                Due::Passed => Ok(Bytes::default()),
            };
            bytes.map(|tail| Tailed::new(tail, now.since(touched)))
        });
        Ok(read.map_err(Refusal::from))
    }

    fn listed(&self, directory: &Location) -> Result<Result<Vec<Location>, Refusal>, Exhausted> {
        Ok(self.files.entries(directory).map_err(Refusal::from))
    }

    fn made(&self, directory: &Location) -> Result<Result<Written, Refusal>, Exhausted> {
        Ok(self.files.create_directories(directory).map(|_made| Written).map_err(Refusal::from))
    }

    fn wrote(&self, file: &Location, text: &Text) -> Result<Result<Written, Refusal>, Exhausted> {
        Ok(self.files.write(file, Bytes::from(text)).map(|_filed| Written).map_err(Refusal::from))
    }

    fn appended(&self, file: &Location, text: &Text) -> Result<Result<Written, Refusal>, Exhausted> {
        Ok(self.files.append(file, &Bytes::from(text)).map(|_filed| Written).map_err(Refusal::from))
    }

    fn fetched(&self, statement: &Statement) -> Result<Result<Vec<Vec<Value>>, Refusal>, Exhausted> {
        Ok(self.store.ask(Read::new(statement.clone())).map_err(Refusal::from))
    }

    fn committed(&self, statements: &[Statement]) -> Result<Result<store_ports::Written, Refusal>, Exhausted> {
        Ok(self.store.ask(Write::new(Commit::from(statements.to_vec()))).map_err(Refusal::from))
    }
}
