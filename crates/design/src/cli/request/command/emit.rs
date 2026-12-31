use file_ports::Location;
use invariants::Ignoring;
use machine::{Answerer, Commit, Driven, Edge, Exhausted, Lock, Read, Refusal, Request, State, Unlock, Write, Written};
use machine_derive::Asking;
use timer_ports::Wall;
use toml_ports::Toml;

use crate::cli::failure::Failure;
use crate::cli::request::Queue;
use crate::cli::request::ignored::Ignored;

#[derive(Debug, Default)]
pub struct Emitted {
    rewrite: Option<Rewrite>,
    commits: Vec<Commit>,
}

#[derive(Debug)]
struct Rewrite {
    write: Option<Write>,
    unlock: Option<Unlock>,
    written: Result<Written, Failure>,
}

#[derive(Debug)]
pub struct Locked {
    file: Location,
    unlock: Option<Unlock>,
}

#[derive(Clone, Debug)]
pub struct Seizing(Location);

#[derive(Debug)]
pub enum Seized {
    Read(Locked, Queue),
    Unread(Locked, Failure),
}

impl Seizing {
    pub fn new(file: Location) -> Seizing {
        Seizing(file)
    }

    fn lock(&self) -> Lock {
        Lock::new(self.0.clone())
    }

    fn read(&self) -> Read {
        Read::new(self.0.clone())
    }
}

impl Request for Seizing {
    type Answer = Seized;

    fn answer<A: Answerer>(&self, answers: &A, now: &mut Wall) -> Result<Seized, Exhausted> {
        let lock = self.lock();
        let locked = lock.answer(answers, now)?;
        let read = self.read().answer(answers, now)?;
        let held = Locked { file: self.0.clone(), unlock: locked.is_ok().then(|| lock.unlock()) };
        Ok(match Queue::locked(locked, read) {
            Ok(queue) => Seized::Read(held, queue),
            Err(failure) => Seized::Unread(held, failure),
        })
    }
}

impl Locked {
    pub fn rewritten(self, before: &Queue, after: &Queue) -> Emitted {
        let text = (after != before).then(|| Toml::written(after)).transpose();
        let (write, written) = match text {
            Ok(toml) => (toml.map(|queued| Write::new(self.file, queued)), Ok(Written)),
            Err(failure) => (None, Err(Failure::Unwritten(failure))),
        };
        Emitted::from(Rewrite { write, unlock: self.unlock, written })
    }

    pub fn released(self) -> Emitted {
        Emitted::from(Rewrite { write: None, unlock: self.unlock, written: Ok(Written) })
    }
}

impl From<Rewrite> for Emitted {
    fn from(rewrite: Rewrite) -> Emitted {
        Emitted { rewrite: Some(rewrite), commits: Vec::new() }
    }
}

#[derive(Asking, Debug)]
pub struct Rewriting<K: Edge<Result<Written, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    write: Option<Write>,
    #[asks]
    unlock: Option<Unlock>,
    #[asks]
    commits: Vec<Commit>,
    written: Result<Written, Failure>,
    then: K,
}

impl Emitted {
    pub fn committed(self, commits: Vec<Commit>) -> Emitted {
        let filled = commits.into_iter().filter(|commit| commit.counted() != store_ports::Written::default());
        Emitted { commits: filled.collect(), ..self }
    }
}

impl<K: Edge<Result<Written, Failure>>> Edge<K> for Emitted
where
    K::Next: Driven,
{
    type Next = Rewriting<K>;

    fn take(self, then: K) -> Rewriting<K> {
        let Emitted { rewrite, commits } = self;
        match rewrite {
            Some(Rewrite { write, unlock, written }) => Rewriting { write, unlock, commits, written, then },
            None => Rewriting { write: None, unlock: None, commits, written: Ok(Written), then },
        }
    }
}

impl<K: Edge<Result<Written, Failure>>> State for Rewriting<K>
where
    K::Next: Driven,
{
    type Next = K::Next;

    fn next(self, RewritingAsks { write: wrote, unlock: unlocked, commits: committed }: Self::Answer) -> K::Next {
        let Rewriting { written, then, .. } = self;
        let released = wrote.into_iter().chain(unlocked).collect::<Result<Vec<Written>, Refusal>>();
        let _stored = committed.into_iter().collect::<Result<Vec<_>, Refusal>>().ignoring(Ignored::Unremembered);
        then.take(written.and(released.map(|_released| Written).map_err(Failure::Unqueued)))
    }
}
