use file_ports::Text;
use invariants::Ignoring;
use machine::{Commit, Driven, Edge, Lock, Patch, Read, Refusal, Request, State, Unlock, Write, Written};
use machine_derive::{Asking, Next};
use toml_ports::Toml;

use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Place, Queue, QueuePatch};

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
    file: Place,
    unlock: Option<Unlock>,
}

#[derive(Debug)]
pub struct Patched {
    file: Place,
    patch: QueuePatch,
}

#[derive(Next, Debug)]
pub enum Applying<K: Edge<Result<Written, Failure>>>
where
    K::Next: Driven,
{
    Rereading(Rereading<K>),
    Rewriting(Rewriting<K>),
}

impl Patched {
    #[must_use]
    pub fn new(file: Place, patch: QueuePatch) -> Patched {
        Patched { file, patch }
    }
}

impl Locked {
    pub fn held(file: Place, locked: &Result<Written, Refusal>) -> Locked {
        let unlock = locked.is_ok().then(|| Unlock::new(file.file()));
        Locked { file, unlock }
    }

    pub fn rewritten(self, before: &Queue, after: &Queue) -> Emitted {
        let written = (after != before).then(|| Toml::written(after)).transpose();
        match written {
            Ok(text) => {
                let write = text.map(|toml| Write::new(self.file.file(), Text::new(toml)));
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
    lock: Lock,
    #[asks]
    read: Read,
    file: Place,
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
        Emitted { commits: commits.into_iter().filter(|commit| !commit.statements().is_empty()).collect(), ..self }
    }
}

impl<K: Edge<Result<Written, Failure>>> Edge<K> for Patched
where
    K::Next: Driven,
{
    type Next = Applying<K>;

    fn take(self, then: K) -> Applying<K> {
        let Patched { file, patch } = self;
        if patch == QueuePatch::default() {
            Applying::Rewriting(Emitted::default().take(then))
        } else {
            let (lock, read) = (Lock::new(file.file()), Read::new(file.file()));
            Applying::Rereading(Rereading { lock, read, file, patch, then })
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

    fn next(self, RereadingAsks { lock: locked, read }: <Self::Asks as Request>::Answer) -> Rewriting<K> {
        let Rereading { file, patch, then, .. } = self;
        let held = Locked::held(file, &locked);
        let emitted = match Queue::locked(locked, read) {
            Ok(before) => held.rewritten(&before, &before.clone().acted(patch)),
            Err(failure) => held.failed(failure),
        };
        emitted.take(then)
    }
}

impl<K: Edge<Result<Written, Failure>>> State for Rewriting<K>
where
    K::Next: Driven,
{
    type Next = K::Next;

    fn next(
        self,
        RewritingAsks { write: wrote, unlock: unlocked, commits: committed }: <Self::Asks as Request>::Answer,
    ) -> K::Next {
        let Rewriting { patched, then, .. } = self;
        let released = wrote.into_iter().chain(unlocked).collect::<Result<Vec<Written>, Refusal>>();
        let _stored = committed.into_iter().collect::<Result<Vec<_>, Refusal>>().ignoring(Ignored::Unremembered);
        then.take(patched.and(released.map(|_released| Written).map_err(Failure::Unqueued)))
    }
}
