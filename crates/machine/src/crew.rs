use std::collections::BTreeMap;
use std::sync::Mutex;

use console_ports::Shown;
use dispatch_ports::{Call, DispatchFailure, Fan};
use file_ports::{Bytes, FileFailure, Files, Location, Locked, Stamp};
use invariants::{Ignoring, Unpoisoned};
use pipeline::Measure;
use port_core::{Pass, Port, Serve};
use store_ports::{Cause, Read, StoreFailure, Value, Write};
use timer_ports::{Deadline, Due, Now, Pause, Wall};

use crate::asked::{Answered, Asked, Refusal, Tailed};
use crate::ignored::Ignored;
use crate::state::{Answerer, Exhausted, Tape};
use crate::statement::{Commit, Statement};

#[derive(Debug)]
pub struct Crew<'ports, C, G, T, F, D> {
    clock: &'ports Port<'ports, C>,
    shell: &'ports Port<'ports, G>,
    console: &'ports Port<'ports, T>,
    files: &'ports F,
    store: &'ports Port<'ports, D>,
    held: Mutex<BTreeMap<Location, Option<Locked>>>,
}

#[derive(Clone, Copy, Debug)]
pub struct Unstored;

impl<'ports, C, G, T, F: Files, D> Crew<'ports, C, G, T, F, D> {
    pub fn new(
        clock: &'ports Port<'ports, C>,
        shell: &'ports Port<'ports, G>,
        console: &'ports Port<'ports, T>,
        files: &'ports F,
        store: &'ports Port<'ports, D>,
    ) -> Crew<'ports, C, G, T, F, D> {
        Crew { clock, shell, console, files, store, held: Mutex::default() }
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

impl<C, G, T, F, D> Crew<'_, C, G, T, F, D>
where
    C: Serve<Now> + Serve<Pause>,
    G: Serve<Call> + Serve<Fan>,
    T: Serve<Shown>,
    F: Files,
    D: Serve<Read<Statement>> + Serve<Write<Commit>>,
{
    pub fn played<E>(&self, run: impl FnOnce(Tape<'_, Self>) -> E) -> E {
        run(Tape::new(self.clock.ask(Now), self))
    }

    fn heard(&self, asked: &Asked, before: Wall) -> Answered {
        let refused = |refusal: Refusal| Answered::Refused(refusal);
        let filed = |filed: Result<Bytes, FileFailure>| match filed {
            Ok(bytes) => Answered::Filed(bytes),
            Err(failure) => Answered::Refused(Refusal::from(failure)),
        };
        match asked {
            Asked::Ran(calls) => {
                let fanned = self.shell.ask(Fan::new(calls.clone()));
                let ran = fanned.into_iter().map(|ran| ran.map_err(Self::refused)).collect();
                Answered::Ran(self.clock.ask(Now).since(before), ran)
            }
            Asked::Paused(pause) => Answered::Waited(self.clock.ask(*pause).since(before)),
            Asked::Said(line) => {
                let _said = self.console.ask(line.clone()).ignoring(Ignored::Unsaid);
                Answered::Waited(self.clock.ask(Now).since(before))
            }
            Asked::Read(file) => filed(self.files.read(file)),
            Asked::ReadFrom(file, from) => filed(self.files.read_from(file, *from.inner())),
            Asked::Tailed(file, length, bound) => {
                let read = self.files.stamps(file).and_then(|stamps| {
                    let (touched, now) = (Wall::from(stamps.dated(Stamp::Touched)), self.clock.ask(Now));
                    let bytes = match Deadline::after(touched, *bound).due(now) {
                        Due::Pending => self.files.tail(file, *length.inner()),
                        Due::Passed => Ok(Bytes::default()),
                    };
                    bytes.map(|tail| Tailed::new(tail, now.since(touched)))
                });
                match read {
                    Ok(tailed) => Answered::Tailed(tailed),
                    Err(failure) => refused(Refusal::from(failure)),
                }
            }
            Asked::Statted(file) => Answered::Kind(self.files.kind(file)),
            Asked::Listed(directory) => match self.files.entries(&Location::from(directory)) {
                Ok(entries) => Answered::Listed(entries),
                Err(failure) => refused(Refusal::from(failure)),
            },
            Asked::Made(file) => filed(self.files.create_directories(file).map(|_made| Bytes::default())),
            Asked::Wrote(file, text) => {
                filed(self.files.write(file, Bytes::from(text.read())).map(|_filed| Bytes::default()))
            }
            Asked::Appended(file, text) => {
                filed(self.files.append(file, &Bytes::from(text.read())).map(|_filed| Bytes::default()))
            }
            Asked::Fetched(statement) => match self.store.ask(Read::new(statement.clone())) {
                Ok(rows) => Answered::Rows(rows),
                Err(failure) => refused(Refusal::from(failure)),
            },
            Asked::Committed(statements) => match self.store.ask(Write::new(Commit::from(statements.clone()))) {
                Ok(written) => Answered::Committed(written),
                Err(failure) => refused(Refusal::from(failure)),
            },
            Asked::Locked(file) => match self.files.lock(file) {
                Ok(locked) => {
                    self.held.lock().unpoisoned().joining(BTreeMap::from([(file.clone(), Some(locked))]));
                    Answered::Filed(Bytes::default())
                }
                Err(failure) => refused(Refusal::from(failure)),
            },
            Asked::Unlocked(file) => {
                let held = self.held.lock().unpoisoned().remove(file).flatten();
                match held.map(|locked| locked.unlock()) {
                    Some(Ok(_unlocked)) => Answered::Filed(Bytes::default()),
                    Some(Err(failure)) => refused(Refusal::said(failure)),
                    None => refused(Refusal::Unrecorded),
                }
            }
        }
    }

    fn refused(failure: DispatchFailure) -> Refusal {
        match failure {
            DispatchFailure::Spawn(source) => Refusal::said(source),
            DispatchFailure::Collect(_) | DispatchFailure::Unjoined => Refusal::said(failure),
        }
    }
}

impl<C, G, T, F, D> Answerer for Crew<'_, C, G, T, F, D>
where
    C: Serve<Now> + Serve<Pause>,
    G: Serve<Call> + Serve<Fan>,
    T: Serve<Shown>,
    F: Files,
    D: Serve<Read<Statement>> + Serve<Write<Commit>>,
{
    fn answered(&self, asked: &[Asked], now: Wall) -> Result<Vec<Answered>, Exhausted> {
        Ok(match asked {
            [single] => vec![self.heard(single, now)],
            several => several.iter().map(|one| self.heard(one, self.clock.ask(Now))).collect(),
        })
    }
}
