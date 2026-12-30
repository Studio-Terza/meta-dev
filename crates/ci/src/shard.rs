use console_ports::{Answer, Argument, Code};
use dispatch_ports::Call;
use file_ports::{Location, Root};
use github_ports::{Annotation, Level, Message};
use logos::Logos;
use machine::{Ended, Exit, FileOf, Make, Refusal, Request, State, Write, Written};
use machine_derive::{Asking, Next};
use newtype::{Count, Newtype};

use crate::failure::Failure;
use crate::mutants::{Scope, Shards, Unselected};

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Bearing {
    #[token("gate")]
    Gate,
    #[token("sweep")]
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
    output: Root,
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
    spawn: Call,
    running: Running,
}

impl TryFrom<&[Argument]> for Shard {
    type Error = Failure;

    fn try_from(given: &[Argument]) -> Result<Shard, Failure> {
        let [bearing, shards, count, carried, output] = given else { return Err(Failure::Usage) };
        Ok(Shard {
            shards: shards.into(),
            carried: carried.into(),
            bearing: bearing.word().ok_or(Failure::Usage)?,
            held: count.spelled().ok_or(Failure::Usage)?,
            output: Root::from(Location::from(output)),
        })
    }
}

impl Shard {
    const WITHIN: &'static str = "mutants.out";
    const CAUGHT: &'static str = "mutants.out/caught.txt";
    const BORNE: &'static str = "mutants: the shard ran";

    fn opened(self, read: <Shard as Request>::Answer) -> Result<Followed, Failure> {
        let ShardAsks { shards: planned, carried: copied } = read;
        let shards = planned?;
        let scopes = shards.scopes(self.held).ok_or(Failure::Unplanned(self.held))?;
        Ok(self.following(scopes, copied?, Vec::new()))
    }

    fn under(&self, done: &[Exit]) -> Location {
        self.output.joined(&Location::from(done.len().to_string()))
    }

    fn unwritable(&self, done: &[Exit], said: Refusal) -> Failure {
        Failure::Unwritable { path: self.under(done), said }
    }

    fn spawn(&self, scope: &Scope, done: &[Exit]) -> Call {
        scope.spawn(&self.under(done), self.bearing)
    }

    fn following(self, scopes: &[Scope], carried: Unselected, done: Vec<Exit>) -> Followed {
        match scopes.split_first() {
            Some((first, rest)) => {
                let make = Make::new(self.under(&done).join(Shard::WITHIN));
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
            (Bearing::Gate, false) => Code::Failed,
            (Bearing::Gate | Bearing::Sweep, _) => Code::Passed,
        };
        Answer::new(code).showing(Annotation::new(level, Message::new(said)))
    }
}

impl State for Shard {
    type Next = Followed;

    fn next(self, read: Self::Answer) -> Followed {
        match self.opened(read) {
            Ok(followed) => followed,
            Err(failure) => Followed::Ended(Ended::new(Err(failure))),
        }
    }
}

impl State for Making {
    type Next = Followed;

    fn next(self, made: Self::Answer) -> Followed {
        let Making { scope, running, .. } = self;
        let Running { shard, scopes, carried, done } = running;
        let caught = FileOf::from(shard.under(&done).join(Shard::CAUGHT));
        let opened = made.map_err(|said| shard.unwritable(&done, said));
        match opened.and_then(|Written| Ok(caught.write(&carried)?)) {
            Ok(write) => Followed::Filing(Filing { write, scope, running: Running { shard, scopes, carried, done } }),
            Err(failure) => Followed::Ended(Ended::new(Err(failure))),
        }
    }
}

impl State for Filing {
    type Next = Followed;

    fn next(self, written: Self::Answer) -> Followed {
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

    fn next(self, ran: Self::Answer) -> Followed {
        let Mutating { spawn, running } = self;
        let Running { shard, scopes, carried, done } = running;
        match ran {
            Ok(spawned) => shard.following(&scopes, carried, done.into_iter().chain([spawned.exit()]).collect()),
            Err(said) => Followed::Ended(Ended::new(Err(Failure::Unstarted(Box::new(spawn), said)))),
        }
    }
}
