use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::SystemTime;

use console_ports::Shown;
use dispatch_ports::{Call, DispatchFailure, Fan};
use file_ports::{Bytes, FileFailure, Files, Locked, Stamp, Stamps, Trailing};
use invariants::{Ignoring, Unpoisoned};
use newtype::Wrapping;
use pipeline::Measure;
use port_core::{Port, Serve};
use store_ports::{Read, Value, Write};
use timer_ports::{Due, Elapsed, Now, Pause, Wall};

use crate::asked::{Aged, Answered, Asked, File, Refusal, Tailed};
use crate::ignored::Ignored;
use crate::state::{Answerer, Heard, Played, Tape};
use crate::statement::{Commit, Statement};

#[derive(Debug)]
pub struct Crew<'ports, C, G, T, F, D = Unstored> {
    clock: &'ports Port<'ports, C>,
    shell: &'ports Port<'ports, G>,
    console: &'ports Port<'ports, T>,
    files: &'ports F,
    store: &'ports D,
    held: Mutex<BTreeMap<File, Option<Locked>>>,
}

pub trait Stores {
    fn fetched(&self, statement: Statement) -> Result<Vec<Vec<Value>>, Refusal>;

    fn committed(&self, commit: Commit) -> Result<store_ports::Written, Refusal>;
}

#[derive(Clone, Copy, Debug)]
pub struct Unstored;

impl<'ports, C, G, T, F: Files> Crew<'ports, C, G, T, F> {
    pub fn new(
        clock: &'ports Port<'ports, C>,
        shell: &'ports Port<'ports, G>,
        console: &'ports Port<'ports, T>,
        files: &'ports F,
    ) -> Crew<'ports, C, G, T, F> {
        Crew { clock, shell, console, files, store: &Unstored, held: Mutex::default() }
    }

    pub fn stored<D: Stores>(self, store: &'ports D) -> Crew<'ports, C, G, T, F, D> {
        let Crew { clock, shell, console, files, held, .. } = self;
        Crew { clock, shell, console, files, store, held }
    }
}

impl<C, G, T, F, D> Crew<'_, C, G, T, F, D>
where
    C: Serve<Now> + Serve<Pause>,
    G: Serve<Call> + Serve<Fan>,
    T: Serve<Shown>,
    F: Files,
    D: Stores,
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
                    let now = SystemTime::from(self.clock.ask(Now));
                    match Due::within(Elapsed::from(stamped.stamps.since(Stamp::Touched, now)), *bound) {
                        Due::Pending => tail(*length.inner()),
                        Due::Passed => Ok(stamped),
                    }
                });
                Answered::Tailed(read.map(|Trailing { bytes, stamps }| Tailed { bytes, aged: self.aged(stamps) }))
            }
            Asked::Statted(file) => Answered::Kind(self.files.kind(file.inner())),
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
            Asked::Fetched(statement) => Answered::Rows(self.store.fetched(statement.clone())),
            Asked::Committed(statements) => Answered::Committed(self.store.committed(Commit::from(statements.clone()))),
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
        let now = SystemTime::from(self.clock.ask(Now));
        let aged = |stamp: Stamp| Elapsed::from(stamps.since(stamp, now));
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
    D: Stores,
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

impl<S: Serve<Read<Statement>> + Serve<Write<Commit>>> Stores for Port<'_, S> {
    fn fetched(&self, statement: Statement) -> Result<Vec<Vec<Value>>, Refusal> {
        self.ask(Read(statement)).map_err(Refusal::said)
    }

    fn committed(&self, commit: Commit) -> Result<store_ports::Written, Refusal> {
        self.ask(Write(commit)).map_err(Refusal::said)
    }
}

impl Stores for Unstored {
    fn fetched(&self, _: Statement) -> Result<Vec<Vec<Value>>, Refusal> {
        Err(Refusal::Unrecorded)
    }

    fn committed(&self, _: Commit) -> Result<store_ports::Written, Refusal> {
        Err(Refusal::Unrecorded)
    }
}
