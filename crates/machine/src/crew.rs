use std::iter;
use std::sync::Mutex;

use console_ports::Console;
use dispatch_ports::{DispatchFailure, Shell};
use file_ports::{Bytes, FileFailure, Files, Locked, Stamp, Trailing};
use invariants::{Ignoring, Unpoisoned};
use newtype::Wrapping;
use pipeline::Measure;
use store_ports::{Store, Value};
use timer_ports::{Clock, Elapsed, Wall};

use crate::asked::{Aged, Answered, Asked, File, Refusal, Tailed};
use crate::ignored::Ignored;
use crate::state::{Played, Tape};
use crate::statement::{Commit, Statement};

#[derive(Debug)]
pub struct Crew<'ports, C: Clock, G: Shell, T: Console, F: Files, D: Stores = Unstored> {
    clock: &'ports C,
    shell: &'ports G,
    console: &'ports T,
    files: &'ports F,
    store: &'ports D,
    held: Mutex<Vec<Locked>>,
}

pub trait Stores {
    fn fetched(&self, statement: Statement) -> Result<Vec<Vec<Value>>, Refusal>;

    fn committed(&self, commit: Commit) -> Result<store_ports::Written, Refusal>;
}

#[derive(Clone, Copy, Debug)]
pub struct Unstored;

#[derive(Debug)]
struct Replay<E> {
    played: Played<E>,
    answers: Vec<Answered>,
}

impl<'ports, C: Clock, G: Shell, T: Console, F: Files> Crew<'ports, C, G, T, F> {
    pub fn new(clock: &'ports C, shell: &'ports G, console: &'ports T, files: &'ports F) -> Crew<'ports, C, G, T, F> {
        Crew { clock, shell, console, files, store: &Unstored, held: Mutex::default() }
    }

    pub fn stored<D: Stores>(self, store: &'ports D) -> Crew<'ports, C, G, T, F, D> {
        let Crew { clock, shell, console, files, held, .. } = self;
        Crew { clock, shell, console, files, store, held }
    }
}

impl<C: Clock, G: Shell, T: Console, F: Files, D: Stores> Crew<'_, C, G, T, F, D> {
    pub fn played<E>(&self, run: impl Fn(Tape<'_>) -> Played<E>) -> Played<E> {
        let start = self.clock.now();
        let first = Replay { played: run(Tape::new(start, &[])), answers: Vec::new() };
        let rounds = iter::successors(Some(first), |replay| {
            let pending = replay.played.asked.get(replay.answers.len());
            pending.map(|asked| {
                let before = start.after(Elapsed::total(replay.answers.iter().map(Answered::took)));
                let heard = match asked {
                    Asked::All(leaves) => {
                        Answered::All(leaves.iter().map(|leaf| self.heard(leaf, self.clock.now())).collect())
                    }
                    single => self.heard(single, before),
                };
                let answers = [replay.answers.clone(), vec![heard]].concat();
                Replay { played: run(Tape::new(start, &answers)), answers }
            })
        });
        rounds.last().map_or_else(|| Played { asked: Vec::new(), ended: None }, |replay| replay.played)
    }

    fn heard(&self, asked: &Asked, before: Wall) -> Answered {
        let filed = |filed: Result<Bytes, FileFailure>| Answered::Filed(filed.map_err(Refusal::from));
        match asked {
            Asked::Ran(calls) => {
                let ran = self.shell.fanned(calls).into_iter().map(|ran| ran.map_err(Self::refused)).collect();
                Answered::Ran(self.clock.now().since(before), ran)
            }
            Asked::Paused(pause) => Answered::Waited(self.clock.paused(*pause).since(before)),
            Asked::Said(line) => {
                let _said = self.console.said(line.read()).ignoring(Ignored::Unsaid);
                Answered::Waited(self.clock.now().since(before))
            }
            Asked::Read(file) => filed(self.files.read(file.inner())),
            Asked::ReadFrom(file, from) => filed(self.files.read_from(file.inner(), from.into_inner())),
            Asked::Tailed(file, length) => {
                Answered::Tailed(self.files.tail(file.inner(), length.into_inner()).map_err(Refusal::from).map(
                    |Trailing { bytes, stamps }| {
                        let aged = |stamp: Stamp| self.clock.now().since(Wall::from(stamps.dated(stamp)));
                        Tailed { bytes, aged: Aged::new(aged(Stamp::Born), aged(Stamp::Touched)) }
                    },
                ))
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
                Answered::Filed(self.files.lock(file.inner()).map_err(Refusal::said).map(|locked| {
                    self.held.lock().unpoisoned().push(locked);
                    Bytes::default()
                }))
            }
            Asked::Unlocked(file) => {
                let mut held = self.held.lock().unpoisoned();
                let released = held.iter().position(|locked| locked.path() == file.inner().as_path());
                let unlocked = released.map(|at| held.remove(at)).ok_or(Refusal::Unrecorded);
                Answered::Filed(
                    unlocked
                        .and_then(|locked| locked.unlock().map_err(Refusal::said))
                        .map(|_unlocked| Bytes::default()),
                )
            }
            Asked::All(_flattened) => Answered::idle(),
        }
    }

    fn refused(failure: DispatchFailure) -> Refusal {
        match failure {
            DispatchFailure::Spawn(source) => Refusal::said(source),
            DispatchFailure::Collect(_) | DispatchFailure::Unjoined | DispatchFailure::Kill(_) => {
                Refusal::said(failure)
            }
        }
    }
}

impl<S: Store> Stores for S {
    fn fetched(&self, statement: Statement) -> Result<Vec<Vec<Value>>, Refusal> {
        self.read(statement).map_err(Refusal::said)
    }

    fn committed(&self, commit: Commit) -> Result<store_ports::Written, Refusal> {
        self.write(commit).map_err(Refusal::said)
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
