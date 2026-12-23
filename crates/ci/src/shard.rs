use cargo_ports::{Bearing, Placed};
use console_ports::{Answer, Argument, Exit};
use dispatch_ports::Ran;
use file_ports::Text;
use github_ports::{Annotation, Level, Message};
use machine::{Answerer, Driven, Ended, Make, Played, Read, Refusal, Spawn, Spawned, Tape, Write, Written};
use machine_derive::{Driven, State};
use number_ports::Count;

use crate::failure::Failure;
use crate::mutants::{Scope, Shards};
use crate::named::{Argued, File};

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

#[derive(derive_more::Display, Debug)]
#[display("mutants: the shard ran: {ran} of {whole} crates as asked")]
struct Borne {
    ran: Count,
    whole: Count,
}

#[derive(Driven, Debug)]
enum Followed {
    Making(Making),
    Filing(Filing),
    Mutating(Mutating),
    Ended(Ended<Result<Answer, Failure>>),
}

#[derive(State, Debug)]
#[state(Next = Followed, by = Running::making)]
struct Making {
    #[asks]
    make: Make,
    scope: Scope,
    running: Running,
}

#[derive(State, Debug)]
#[state(Next = Followed, by = Running::reading)]
struct Reading {
    #[asks]
    reads: Vec<Read>,
    files: Vec<File>,
    shard: Shard,
}

#[derive(State, Debug)]
#[state(Next = Followed, by = Running::filing)]
struct Filing {
    #[asks]
    write: Write,
    scope: Scope,
    running: Running,
}

#[derive(State, Debug)]
#[state(Next = Followed, by = Running::mutating)]
struct Mutating {
    #[asks]
    spawn: Spawn,
    running: Running,
}

impl Argued for Shard {
    fn argued(given: &[Argument]) -> Option<Shard> {
        let [bearing, shards, held, carried, output] = given else { return None };
        Some(Shard {
            bearing: bearing.named()?,
            shards: File::from(shards),
            held: held.named()?,
            carried: File::from(carried),
            output: File::from(output),
        })
    }
}

impl Shard {
    pub(crate) fn played<A: Answerer>(self, tape: Tape<A>) -> Played<Result<Answer, Failure>> {
        let files = vec![self.shards.clone(), self.carried.clone()];
        Reading { reads: File::reads(&files), files, shard: self }.driven(tape)
    }

    fn running(self, texts: &[Text]) -> Result<Running, Failure> {
        let [planned, carried] = texts else { return Err(Failure::Usage) };
        let scopes = Shards::read(planned)?.scopes(self.held).ok_or(Failure::Unplanned(self.held))?;
        Ok(Running { shard: self, scopes, carried: carried.clone(), done: Vec::new() })
    }
}

impl Running {
    fn output(&self) -> File {
        self.shard.output.numbered(Count::of(&self.done))
    }

    fn unwritable(self, said: Refusal) -> Followed {
        Followed::Ended(Ended(Err(Failure::Unwritable { path: self.output(), said })))
    }

    fn following(self) -> Followed {
        match self.scopes.split_first() {
            Some((first, rest)) => Followed::Making(Making {
                make: Make(self.output().holding(Placed::Mutants).asked()),
                scope: first.clone(),
                running: Running { scopes: rest.to_vec(), ..self },
            }),
            None => Followed::Ended(Ended(Ok(self.borne()))),
        }
    }

    fn borne(&self) -> Answer {
        let ran = Count::of(self.done.iter().filter(|ran| ran.succeeded().is_some()));
        let whole = Count::of(&self.done);
        let (level, exit) = match self.shard.bearing {
            _either if ran == whole => (Level::Notice, Exit::Clean),
            Bearing::Sweep => (Level::Warning, Exit::Clean),
            Bearing::Gate => (Level::Error, Exit::Failed),
        };
        Answer::from(exit).showing(Annotation::new(level, Message::told(&Borne { ran, whole })))
    }

    fn reading(state: Reading, read: Vec<Result<Text, Refusal>>) -> Followed {
        let Reading { files, shard, .. } = state;
        match File::texts(files, read).and_then(|texts| shard.running(&texts)) {
            Ok(running) => running.following(),
            Err(failure) => Followed::Ended(Ended(Err(failure))),
        }
    }

    fn making(state: Making, made: Result<Written, Refusal>) -> Followed {
        let Making { scope, running, .. } = state;
        match made {
            Ok(Written) => {
                let write = Write(running.output().holding(Placed::Caught).asked(), running.carried.clone());
                Followed::Filing(Filing { write, scope, running })
            }
            Err(said) => running.unwritable(said),
        }
    }

    fn filing(state: Filing, written: Result<Written, Refusal>) -> Followed {
        let Filing { scope, running, .. } = state;
        match written {
            Ok(Written) => {
                let spawn = Spawn::from(scope.mutants(running.shard.bearing, &running.output()));
                Followed::Mutating(Mutating { spawn, running })
            }
            Err(said) => running.unwritable(said),
        }
    }

    fn mutating(state: Mutating, spawned: Spawned) -> Followed {
        let Mutating { spawn, running } = state;
        match spawned.ran {
            Ok(ran) => Running { done: running.done.into_iter().chain([ran]).collect(), ..running }.following(),
            Err(said) => Followed::Ended(Ended(Err(Failure::Unstarted { program: spawn.program, said }))),
        }
    }
}
