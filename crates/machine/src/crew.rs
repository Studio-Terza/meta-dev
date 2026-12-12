use std::collections::BTreeMap;
use std::sync::Mutex;

use console_ports::Shown;
use dispatch_ports::{Call, DispatchFailure, Fan};
use file_ports::{Bytes, FileFailure, Files, Locked, Stamp, Stamps, Trailing};
use invariants::{Ignoring, Unpoisoned};
use newtype::Wrapping;
use pipeline::Measure;
use port_core::{Pass, Port, Serve};
use store_ports::{Cause, Read, StoreFailure, Value, Write};
use timer_ports::{Deadline, Due, Now, Pause, Wall};

use crate::asked::{Aged, Answered, Asked, File, Refusal, Tailed};
use crate::ignored::Ignored;
use crate::state::{Answerer, Heard, Played, Tape};
use crate::statement::{Commit, Statement};

#[derive(Debug)]
pub struct Crew<'ports, C, G, T, F, D> {
    clock: &'ports Port<'ports, C>,
    shell: &'ports Port<'ports, G>,
    console: &'ports Port<'ports, T>,
    files: &'ports F,
    store: &'ports Port<'ports, D>,
    held: Mutex<BTreeMap<File, Option<Locked>>>,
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
    pub fn played<E>(&self, run: impl FnOnce(Tape<&Self>) -> Played<E>) -> Played<E> {
        run(Tape::new(self.clock.ask(Now), self))
    }

    fn heard(&self, asked: &Asked, before: Wall) -> Answered {
        let filed = |filed: Result<Bytes, FileFailure>| Answered::Filed(filed.map_err(Refusal::from));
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
            Asked::Read(file) => filed(self.files.read(file.inner())),
            Asked::ReadFrom(file, from) => filed(self.files.read_from(file.inner(), *from.inner())),
            Asked::Tailed(file, length, bound) => {
                let tail = |last: u64| self.files.tail(file.inner(), last).map_err(Refusal::from);
                let read = tail(0).and_then(|stamped| {
                    let touched = Wall::from(stamped.stamps.dated(Stamp::Touched));
                    match Deadline::after(touched, *bound).due(self.clock.ask(Now)) {
                        Due::Pending => tail(*length.inner()),
                        Due::Passed => Ok(stamped),
                    }
                });
                Answered::Tailed(read.map(|Trailing { bytes, stamps }| Tailed { bytes, aged: self.aged(stamps) }))
            }
            Asked::Statted(file) => Answered::Kind(self.files.kind(file.inner())),
            Asked::Resolved(file) => {
                Answered::Resolved(self.files.canonical(file.inner()).map(File::new).map_err(Refusal::from))
            }
            Asked::Listed(file) => {
                let listed = self.files.entries(file.inner()).map_err(Refusal::from);
                Answered::Listed(listed.map(|entries| entries.into_iter().map(File::new).collect()))
            }
            Asked::Made(file) => filed(self.files.create_directories(file.inner()).map(|_made| Bytes::default())),
            Asked::Wrote(file, text) => {
                filed(self.files.write(file.inner(), Bytes::from(text.read())).map(|_filed| Bytes::default()))
            }
            Asked::Appended(file, text) => {
                filed(self.files.append(file.inner(), &Bytes::from(text.read())).map(|_filed| Bytes::default()))
            }
            Asked::Fetched(statement) => Answered::Rows(self.store.ask(Read(statement.clone())).map_err(Refusal::said)),
            Asked::Committed(statements) => {
                let commit = Write(Commit::from(statements.clone()));
                Answered::Committed(self.store.ask(commit).map_err(Refusal::said))
            }
            Asked::Locked(file) => {
                Answered::Filed(self.files.lock(file.inner()).map_err(Refusal::from).map(|locked| {
                    self.held.lock().unpoisoned().joining(BTreeMap::from([(file.clone(), Some(locked))]));
                    Bytes::default()
                }))
            }
            Asked::Unlocked(file) => {
                let held = self.held.lock().unpoisoned().remove(file).flatten();
                let unlocked = held.ok_or(Refusal::Unrecorded);
                Answered::Filed(
                    unlocked
                        .and_then(|locked| locked.unlock().map_err(Refusal::said))
                        .map(|_unlocked| Bytes::default()),
                )
            }
            Asked::All(_flattened) => Answered::idle(),
        }
    }

    fn aged(&self, stamps: Stamps) -> Aged {
        let aged = |stamp: Stamp| self.clock.ask(Now).since(Wall::from(stamps.dated(stamp)));
        Aged::new(aged(Stamp::Born), aged(Stamp::Touched))
    }

    fn refused(failure: DispatchFailure) -> Refusal {
        match failure {
            DispatchFailure::Spawn(source) => Refusal::said(source),
            DispatchFailure::Collect(_) | DispatchFailure::Unjoined => Refusal::said(failure),
        }
    }
}

impl<C, G, T, F, D> Answerer for &Crew<'_, C, G, T, F, D>
where
    C: Serve<Now> + Serve<Pause>,
    G: Serve<Call> + Serve<Fan>,
    T: Serve<Shown>,
    F: Files,
    D: Serve<Read<Statement>> + Serve<Write<Commit>>,
{
    fn answered(self, asked: &Asked, now: Wall) -> Heard<Self> {
        let answered = match asked {
            Asked::All(leaves) => {
                Answered::All(leaves.iter().map(|leaf| self.heard(leaf, self.clock.ask(Now))).collect())
            }
            single => self.heard(single, now),
        };
        Heard { answered: Some(answered), rest: self }
    }
}
