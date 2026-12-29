use std::process::ExitCode;

use console_ports::{Answer, Argument};
use file_ports::Location;
use github_ports::{Annotation, Level, Message};
use machine::{Asking, Ended, Exit, File, FileOf, Make, Refusal, Request, Spawn, State, Write, Written};
use machine_derive::{Asking, Next};
use newtype::{Newtype, Wrapping};

use crate::failure::Failure;
use crate::mutants::{Scope, Shards, Unselected};
use crate::named::{Count, Filed, Program, Word};

#[derive(strum::EnumString, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "lowercase")]
pub(crate) enum Bearing {
    Gate,
    Sweep,
}

#[derive(Asking, Debug)]
pub(crate) struct Shard {
    #[asks]
    shards: FileOf<Shards>,
    #[asks]
    carried: FileOf<Unselected>,
    bearing: Bearing,
    held: Count,
    output: File,
}

#[derive(Debug)]
struct Running {
    shard: Shard,
    scopes: Vec<Scope>,
    carried: Unselected,
    done: Vec<Exit>,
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

impl TryFrom<&[Argument]> for Shard {
    type Error = Failure;

    fn try_from(given: &[Argument]) -> Result<Shard, Failure> {
        let [bearing, shards, count, carried, output] = given else { return Err(Failure::Usage) };
        Ok(Shard {
            shards: shards.into(),
            carried: carried.into(),
            bearing: Word::spelled(bearing).ok_or(Failure::Usage)?,
            held: Word::spelled(count).map(Count::new).ok_or(Failure::Usage)?,
            output: output.into(),
        })
    }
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

    fn opened(self, read: <<Shard as Asking>::Asks as Request>::Answer) -> Result<Followed, Failure> {
        let ShardAsks { shards: planned, carried: copied } = read;
        let shards = planned?;
        let scopes = shards.scopes(self.held).ok_or(Failure::Unplanned(self.held))?;
        Ok(self.following(scopes, copied?, Vec::new()))
    }

    fn under(&self, done: &[Exit]) -> Location {
        self.output.inner().join(done.len().to_string())
    }

    fn unwritable(&self, done: &[Exit], said: Refusal) -> Failure {
        Failure::Unwritable { path: Filed::new(self.under(done).display().to_string()), said }
    }

    fn spawn(&self, scope: &Scope, done: &[Exit]) -> Spawn {
        let borne: &[&str] = match self.bearing {
            Bearing::Gate => &Shard::GATING,
            Bearing::Sweep => &Shard::SWEEPING,
        };
        let fixed = Shard::FIXED.iter().map(|word| (*word).to_owned());
        let named = [String::from(Shard::OUTPUT), self.under(done).display().to_string()];
        let scoped = scope.inner().iter().map(|word| word.inner().clone());
        let passed = borne.iter().map(|word| (*word).to_owned());
        let arguments = fixed.chain(named).chain(scoped).chain(passed);
        Spawn::new(
            machine::Program::new(String::from(Shard::PROGRAM)),
            arguments.map(machine::Word::new).collect(),
            File::new(Location::from(Shard::CURRENT)),
        )
    }

    fn following(self, scopes: &[Scope], carried: Unselected, done: Vec<Exit>) -> Followed {
        match scopes.split_first() {
            Some((first, rest)) => {
                let make = Make::new(File::new(self.under(&done).join(Shard::WITHIN)));
                let scope = first.clone();
                let running = Running { shard: self, scopes: rest.to_vec(), carried, done };
                Followed::Making(Making { make, scope, running })
            }
            None => Followed::Ended(Ended::new(Ok(self.borne(&done)))),
        }
    }

    fn borne(&self, done: &[Exit]) -> Answer {
        let ran = done.iter().filter(|exit| **exit == Exit::Passed).count();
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
        match self.opened(read) {
            Ok(followed) => followed,
            Err(failure) => Followed::Ended(Ended::new(Err(failure))),
        }
    }
}

impl State for Making {
    type Next = Followed;

    fn next(self, made: <Self::Asks as Request>::Answer) -> Followed {
        let Making { scope, running, .. } = self;
        let Running { shard, scopes, carried, done } = running;
        let caught = FileOf::from(File::new(shard.under(&done).join(Shard::CAUGHT)));
        let opened = made.map_err(|said| shard.unwritable(&done, said));
        match opened.and_then(|Written| Ok(caught.write(&carried)?)) {
            Ok(write) => Followed::Filing(Filing { write, scope, running: Running { shard, scopes, carried, done } }),
            Err(failure) => Followed::Ended(Ended::new(Err(failure))),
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
            Err(said) => Followed::Ended(Ended::new(Err(shard.unwritable(&done, said)))),
        }
    }
}

impl State for Mutating {
    type Next = Followed;

    fn next(self, ran: <Self::Asks as Request>::Answer) -> Followed {
        let Mutating { running, .. } = self;
        let Running { shard, scopes, carried, done } = running;
        match ran {
            Ok(spawned) => shard.following(&scopes, carried, done.into_iter().chain([spawned.exit()]).collect()),
            Err(said) => {
                let program = Program::new(String::from(Shard::PROGRAM));
                Followed::Ended(Ended::new(Err(Failure::Unstarted { program, said })))
            }
        }
    }
}
