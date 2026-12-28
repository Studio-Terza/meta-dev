use std::process::ExitCode;

use console_ports::Answer;
use dispatch_ports::Ran;
use file_ports::{Location, Text};
use github_ports::{Annotation, Level, Message};
use machine::{Ended, Make, Read, Request, Spawn, State, Write, Written};
use machine_derive::{Asking, Next};
use newtype::Wrapping;

use crate::failure::Failure;
use crate::mutants::{Scope, Shards};
use crate::named::{Count, File, Program};

#[derive(strum::EnumString, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "lowercase")]
pub(crate) enum Bearing {
    Gate,
    Sweep,
}

#[derive(Asking, Debug)]
pub(crate) struct Shard {
    #[asks]
    reads: Vec<Read>,
    bearing: Bearing,
    shards: File,
    held: Count,
    carried: File,
    output: File,
}

#[derive(Debug)]
struct Running {
    shard: Shard,
    scopes: Vec<Scope>,
    carried: Text,
    done: Vec<Ran>,
}

#[derive(Next, Debug)]
pub(crate) enum Followed {
    Making(Making),
    Filing(Filing),
    Mutating(Mutating),
    Ended(Ended<Result<Answer, Failure>>),
}

#[derive(Asking, Debug)]
pub(crate) struct Making {
    #[asks]
    make: Make,
    scope: Scope,
    running: Running,
}

#[derive(Asking, Debug)]
pub(crate) struct Filing {
    #[asks]
    write: Write,
    scope: Scope,
    running: Running,
}

#[derive(Asking, Debug)]
pub(crate) struct Mutating {
    #[asks]
    spawn: Spawn,
    running: Running,
}

impl Shard {
    const PROGRAM: &'static str = "cargo";
    const FIXED: [&'static str; 3] = ["mutants", "--colors", "never"];
    const GATING: [&'static str; 1] = ["--iterate"];
    const SWEEPING: [&'static str; 2] = ["--", "--no-fail-fast"];
    const OUTPUT: &'static str = "--output";
    const CURRENT: &'static str = ".";
    const WITHIN: &'static str = "mutants.out";
    const CAUGHT: &'static str = "mutants.out/caught.txt";
    const BORNE: &'static str = "mutants: the shard ran";

    pub(crate) fn new(bearing: Bearing, [shards, carried, output]: [File; 3], held: Count) -> Shard {
        let reads = vec![Read(shards.asked()), Read(carried.asked())];
        Shard { reads, bearing, shards, held, carried, output }
    }

    fn under(&self, done: &[Ran]) -> File {
        self.output.joined(&File::new(Location::from(format!("{}", done.len()))))
    }

    fn spawn(&self, scope: &Scope, done: &[Ran]) -> Spawn {
        let borne: &[&str] = match self.bearing {
            Bearing::Gate => &Shard::GATING,
            Bearing::Sweep => &Shard::SWEEPING,
        };
        let fixed = Shard::FIXED.iter().map(|word| (*word).to_owned());
        let named = [String::from(Shard::OUTPUT), self.under(done).inner().display().to_string()];
        let scoped = scope.inner().iter().map(|word| word.inner().clone());
        let passed = borne.iter().map(|word| (*word).to_owned());
        let arguments = fixed.chain(named).chain(scoped).chain(passed);
        Spawn {
            program: machine::Program::new(String::from(Shard::PROGRAM)),
            arguments: arguments.map(machine::Word::new).collect(),
            directory: machine::File::new(Location::from(Shard::CURRENT)),
        }
    }

    fn following(self, scopes: &[Scope], carried: Text, done: Vec<Ran>) -> Followed {
        match scopes.split_first() {
            Some((first, rest)) => {
                let within = self.under(&done).joined(&File::new(Location::from(Shard::WITHIN)));
                let make = Make(within.asked());
                let scope = first.clone();
                let running = Running { shard: self, scopes: rest.to_vec(), carried, done };
                Followed::Making(Making { make, scope, running })
            }
            None => Followed::Ended(Ended(Ok(self.borne(&done)))),
        }
    }

    fn borne(&self, done: &[Ran]) -> Answer {
        let ran = done.iter().filter(|ran| ran.succeeded().is_some()).count();
        let said = format!("{}: {ran} of {} crates as asked", Shard::BORNE, done.len());
        let whole = ran == done.len();
        let level = match (self.bearing, whole) {
            (_, true) => Level::Notice,
            (Bearing::Sweep, false) => Level::Warning,
            (Bearing::Gate, false) => Level::Error,
        };
        let code = match (self.bearing, whole) {
            (Bearing::Gate, false) => ExitCode::FAILURE,
            (Bearing::Gate | Bearing::Sweep, _) => ExitCode::SUCCESS,
        };
        Answer::new(code).showing(Annotation::new(level, Message::new(said)))
    }
}

impl State for Shard {
    type Next = Followed;

    fn next(self, read: <Self::Asks as Request>::Answer) -> Followed {
        let held = self.held;
        let files = [self.shards.clone(), self.carried.clone()];
        let listed = File::texts(files, read).and_then(|[planned, carried]: [Text; 2]| {
            let shards = Shards::read(&planned)?;
            let scopes = shards.scopes(held).map(<[Scope]>::to_vec).ok_or(Failure::Unplanned(held))?;
            Ok((scopes, carried))
        });
        match listed {
            Ok((scopes, carried)) => self.following(&scopes, carried, Vec::new()),
            Err(failure) => Followed::Ended(Ended(Err(failure))),
        }
    }
}

impl State for Making {
    type Next = Followed;

    fn next(self, made: <Self::Asks as Request>::Answer) -> Followed {
        let Making { scope, running, .. } = self;
        let Running { shard, scopes, carried, done } = running;
        match made {
            Ok(Written) => {
                let caught = shard.under(&done).joined(&File::new(Location::from(Shard::CAUGHT)));
                let write = Write(caught.asked(), carried.clone());
                Followed::Filing(Filing { write, scope, running: Running { shard, scopes, carried, done } })
            }
            Err(said) => {
                let path = shard.under(&done);
                Followed::Ended(Ended(Err(Failure::Unwritable { path, said })))
            }
        }
    }
}

impl State for Filing {
    type Next = Followed;

    fn next(self, written: <Self::Asks as Request>::Answer) -> Followed {
        let Filing { scope, running, .. } = self;
        let Running { shard, scopes, carried, done } = running;
        match written {
            Ok(Written) => {
                let spawn = shard.spawn(&scope, &done);
                Followed::Mutating(Mutating { spawn, running: Running { shard, scopes, carried, done } })
            }
            Err(said) => {
                let path = shard.under(&done);
                Followed::Ended(Ended(Err(Failure::Unwritable { path, said })))
            }
        }
    }
}

impl State for Mutating {
    type Next = Followed;

    fn next(self, spawned: <Self::Asks as Request>::Answer) -> Followed {
        let Mutating { running, .. } = self;
        let Running { shard, scopes, carried, done } = running;
        match spawned.ran {
            Ok(ran) => shard.following(&scopes, carried, done.into_iter().chain([ran]).collect()),
            Err(said) => {
                let program = Program::new(String::from(Shard::PROGRAM));
                Followed::Ended(Ended(Err(Failure::Unstarted { program, said })))
            }
        }
    }
}
