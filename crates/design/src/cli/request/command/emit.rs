use file_ports::{Location, Text};
use invariants::Ignoring;
use machine::{
    Answered, Asked, Commit, Driven, Edge, Hearing, Lock, Patch, Read, Refusal, Request, State, Unlock, Write, Written,
};
use machine_derive::{Asking, Next};
use timer_ports::Wall;
use toml_ports::Toml;

use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Cause, Churned, Queue, QueuePatch, Raising, Target};

#[derive(Debug, Default)]
pub struct Emitted {
    rewrite: Option<Rewrite>,
    commits: Vec<Commit>,
}

#[derive(Debug)]
struct Rewrite {
    write: Option<Write>,
    unlock: Option<Unlock>,
    patched: Result<Written, Failure>,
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

#[derive(Debug)]
pub struct Patched {
    seizing: Seizing,
    patch: QueuePatch,
}

#[derive(Clone, Debug)]
pub struct Filing {
    queue: Option<Seizing>,
    from: Location,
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

    fn asked(&self, now: Wall) -> Vec<Asked> {
        [self.lock().asked(now), self.read().asked(now)].concat()
    }

    fn heard(&self, answered: &[Answered], now: Wall) -> Seized {
        let mut hearing = Hearing::new(answered, now);
        let lock = self.lock();
        let (locked, read) = (hearing.heard(&lock), hearing.heard(&self.read()));
        let held = Locked { file: self.0.clone(), unlock: locked.is_ok().then(|| lock.unlock()) };
        match Queue::locked(locked, read) {
            Ok(queue) => Seized::Read(held, queue),
            Err(failure) => Seized::Unread(held, failure),
        }
    }
}

#[derive(Next, Debug)]
pub enum Applying<K: Edge<Result<Written, Failure>>>
where
    K::Next: Driven,
{
    Rereading(Rereading<K>),
    Rewriting(Rewriting<K>),
}

impl Filing {
    pub fn new(queue: Option<Seizing>, from: Location) -> Filing {
        Filing { queue, from }
    }

    pub fn queued(&self) -> Option<&Filing> {
        self.queue.as_ref().map(|_file| self)
    }

    pub fn escalated(&self, at: Target, cause: Cause) -> Option<Patched> {
        self.patched(Queue::escalation(Some(at), cause, &self.from))
    }

    pub fn raised(&self, queue: &Queue, raised: Vec<Raising>, churned: &[Churned]) -> Option<Patched> {
        self.patched(queue.raising(raised, churned, &self.from))
    }

    fn patched(&self, patch: QueuePatch) -> Option<Patched> {
        self.queue.clone().map(|seizing| Patched { seizing, patch })
    }
}

impl Locked {
    pub fn rewritten(self, before: &Queue, after: &Queue) -> Emitted {
        let written = (after != before).then(|| Toml::written(after)).transpose();
        match written {
            Ok(text) => {
                let write = text.map(|toml| Write::new(self.file.clone(), Text::new(toml)));
                Emitted::from(Rewrite { write, unlock: self.unlock, patched: Ok(Written) })
            }
            Err(failure) => self.failed(Failure::Unwritten(failure)),
        }
    }

    pub fn released(self) -> Emitted {
        Emitted::from(Rewrite { write: None, unlock: self.unlock, patched: Ok(Written) })
    }

    fn failed(self, failure: Failure) -> Emitted {
        Emitted::from(Rewrite { write: None, unlock: self.unlock, patched: Err(failure) })
    }
}

impl From<Rewrite> for Emitted {
    fn from(rewrite: Rewrite) -> Emitted {
        Emitted { rewrite: Some(rewrite), commits: Vec::new() }
    }
}

#[derive(Asking, Debug)]
pub struct Rereading<K: Edge<Result<Written, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    seizing: Seizing,
    patch: QueuePatch,
    then: K,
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
    patched: Result<Written, Failure>,
    then: K,
}

impl Emitted {
    pub fn committed(self, commits: Vec<Commit>) -> Emitted {
        let filled = commits.into_iter().filter(|commit| commit.counted() != store_ports::Written::default());
        Emitted { commits: filled.collect(), ..self }
    }
}

impl<K: Edge<Result<Written, Failure>>> Edge<K> for Patched
where
    K::Next: Driven,
{
    type Next = Applying<K>;

    fn take(self, then: K) -> Applying<K> {
        let Patched { seizing, patch } = self;
        if patch == QueuePatch::default() {
            Applying::Rewriting(Emitted::default().take(then))
        } else {
            Applying::Rereading(Rereading { seizing, patch, then })
        }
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
            Some(Rewrite { write, unlock, patched }) => Rewriting { write, unlock, commits, patched, then },
            None => Rewriting { write: None, unlock: None, commits, patched: Ok(Written), then },
        }
    }
}

impl<K: Edge<Result<Written, Failure>>> State for Rereading<K>
where
    K::Next: Driven,
{
    type Next = Rewriting<K>;

    fn next(self, seized: Self::Answer) -> Rewriting<K> {
        let Rereading { patch, then, .. } = self;
        let emitted = match seized {
            Seized::Read(held, before) => held.rewritten(&before, &before.clone().acted(patch)),
            Seized::Unread(held, failure) => held.failed(failure),
        };
        emitted.take(then)
    }
}

impl<K: Edge<Result<Written, Failure>>> State for Rewriting<K>
where
    K::Next: Driven,
{
    type Next = K::Next;

    fn next(self, RewritingAsks { write: wrote, unlock: unlocked, commits: committed }: Self::Answer) -> K::Next {
        let Rewriting { patched, then, .. } = self;
        let released = wrote.into_iter().chain(unlocked).collect::<Result<Vec<Written>, Refusal>>();
        let _stored = committed.into_iter().collect::<Result<Vec<_>, Refusal>>().ignoring(Ignored::Unremembered);
        then.take(patched.and(released.map(|_released| Written).map_err(Failure::Unqueued)))
    }
}
