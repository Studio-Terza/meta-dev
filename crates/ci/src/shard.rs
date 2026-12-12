use std::process::ExitCode;

use console_ports::{Answer, Argument};
use dispatch_ports::Ran;
use file_ports::{Location, Text};
use github_ports::{Annotation, Level, Message};
use machine::{
    Answerer, Driven, Ended, Make, Next, Played, Read, Refusal, Spawn, Spawned, State, Tape, Write, Written,
};
use newtype::Wrapping;

use crate::failure::Failure;
use crate::mutants::{Scope, Shards};
use crate::named::{Count, File, Program};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bearing {
    Gate,
    Sweep,
}

#[derive(Clone, Debug)]
pub struct Shard {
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
enum Followed {
    Making(Making),
    Filing(Filing),
    Mutating(Mutating),
    Ended(Ended<Result<Answer, Failure>>),
}

#[derive(State, Debug)]
#[state(Next = Followed, by = Shard::making)]
struct Making {
    #[asks]
    make: Make,
    scope: Scope,
    running: Running,
}

#[derive(State, Debug)]
#[state(Next = Followed, by = Shard::reading)]
struct Reading {
    #[asks]
    reads: Vec<Read>,
    shard: Shard,
}

#[derive(State, Debug)]
#[state(Next = Followed, by = Shard::filing)]
struct Filing {
    #[asks]
    write: Write,
    scope: Scope,
    running: Running,
}

#[derive(State, Debug)]
#[state(Next = Followed, by = Shard::mutating)]
struct Mutating {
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
        Shard { bearing, shards, held, carried, output }
    }

    pub(crate) fn played<A: Answerer>(self, tape: Tape<A>) -> Played<Result<Answer, Failure>> {
        Reading { reads: File::reads(&self.inputs()), shard: self }.driven(tape)
    }

    fn inputs(&self) -> [File; 2] {
        [self.shards.clone(), self.carried.clone()]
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

    fn making(state: Making, made: Result<Written, Refusal>) -> Followed {
        let Making { scope, running, .. } = state;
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

    fn reading(state: Reading, read: Vec<Result<Text, Refusal>>) -> Followed {
        let Reading { shard, .. } = state;
        let held = shard.held;
        let listed = File::texts(shard.inputs(), read).and_then(|[planned, carried]: [Text; 2]| {
            let shards = Shards::read(&planned)?;
            let scopes = shards.scopes(held).map(<[Scope]>::to_vec).ok_or(Failure::Unplanned(held))?;
            Ok((scopes, carried))
        });
        match listed {
            Ok((scopes, carried)) => shard.following(&scopes, carried, Vec::new()),
            Err(failure) => Followed::Ended(Ended(Err(failure))),
        }
    }

    fn filing(state: Filing, written: Result<Written, Refusal>) -> Followed {
        let Filing { scope, running, .. } = state;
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

    fn mutating(state: Mutating, spawned: Spawned) -> Followed {
        let Mutating { running, .. } = state;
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

impl Bearing {
    const GATE: &'static str = "gate";
    const SWEPT: &'static str = "sweep";

    pub(crate) fn read(argument: &Argument) -> Option<Bearing> {
        match argument.as_os_str().to_str() {
            Some(Bearing::GATE) => Some(Bearing::Gate),
            Some(Bearing::SWEPT) => Some(Bearing::Sweep),
            _unread => None,
        }
    }
}
