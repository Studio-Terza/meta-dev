use file_ports::Text;
use machine::{Both, Commit, Driven, Edge, Lock, Patch, Read, Refusal, Request, State, Unlock, Write, Written};
use machine_derive::{Asking, Next};
use toml_ports::Toml;

use crate::cli::failure::Failure;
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
    patched: Result<(), Failure>,
}

#[derive(Debug)]
pub struct Locked {
    file: Place,
    unlock: Option<Unlock>,
}

#[derive(Debug)]
pub struct Taken {
    pub locked: Locked,
    pub queue: Result<Queue, Failure>,
}

#[derive(Debug)]
pub struct Patched {
    pub file: Place,
    pub patch: QueuePatch,
}

#[derive(Debug)]
pub struct Applied {
    pub queued: Result<(), Failure>,
    pub stored: Result<(), Refusal>,
}

#[derive(Next, Debug)]
pub enum Applying<K: Edge<Applied>>
where
    K::Next: Driven,
{
    Rereading(Rereading<K>),
    Rewriting(Rewriting<K>),
}

impl Locked {
    pub fn held(file: Place, locked: Result<Written, Refusal>, read: Result<Text, Refusal>) -> Taken {
        let unlock = locked.is_ok().then(|| Unlock(file.file()));
        let queue = locked.map_err(Failure::Unqueued).and_then(|_locked| Queue::heard(read));
        Taken { locked: Locked { file, unlock }, queue }
    }

    pub fn rewritten(self, before: &Queue, after: &Queue) -> Emitted {
        let Locked { file, unlock } = self;
        let written = (after != before).then(|| Toml::written(after)).transpose();
        let rewrite = match written {
            Ok(text) => {
                Rewrite { write: text.map(|toml| Write(file.file(), Text::new(toml))), unlock, patched: Ok(()) }
            }
            Err(failure) => Rewrite { write: None, unlock, patched: Err(Failure::Unwritten(failure)) },
        };
        Emitted { rewrite: Some(rewrite), commits: Vec::new() }
    }

    pub fn released(held: Option<Locked>) -> Emitted {
        let rewrite = held.map(|Locked { unlock, .. }| Rewrite { write: None, unlock, patched: Ok(()) });
        Emitted { rewrite, commits: Vec::new() }
    }
}

#[derive(Asking, Debug)]
pub struct Rereading<K: Edge<Applied>>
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
pub struct Rewriting<K: Edge<Applied>>
where
    K::Next: Driven,
{
    #[asks]
    write: Option<Write>,
    #[asks]
    unlock: Option<Unlock>,
    #[asks]
    commits: Vec<Commit>,
    patched: Result<(), Failure>,
    then: K,
}

impl Emitted {
    pub fn committed(self, commits: Vec<Commit>) -> Emitted {
        Emitted { commits: commits.into_iter().filter(|commit| !commit.statements().is_empty()).collect(), ..self }
    }
}

impl<K: Edge<Applied>> Edge<K> for Patched
where
    K::Next: Driven,
{
    type Next = Applying<K>;

    fn take(self, then: K) -> Applying<K> {
        let Patched { file, patch } = self;
        if patch == QueuePatch::default() {
            Applying::Rewriting(Emitted::default().take(then))
        } else {
            let (lock, read) = (Lock(file.file()), Read(file.file()));
            Applying::Rereading(Rereading { lock, read, file, patch, then })
        }
    }
}

impl<K: Edge<Applied>> Edge<K> for Emitted
where
    K::Next: Driven,
{
    type Next = Rewriting<K>;

    fn take(self, then: K) -> Rewriting<K> {
        let Emitted { rewrite, commits } = self;
        match rewrite {
            Some(Rewrite { write, unlock, patched }) => Rewriting { write, unlock, commits, patched, then },
            None => Rewriting { write: None, unlock: None, commits, patched: Ok(()), then },
        }
    }
}

impl<K: Edge<Applied>> State for Rereading<K>
where
    K::Next: Driven,
{
    type Next = Rewriting<K>;

    fn next(self, Both(locked, read): <Self::Asks as Request>::Answer) -> Rewriting<K> {
        let Rereading { file, patch, then, .. } = self;
        let Taken { locked: held, queue } = Locked::held(file, locked, read);
        match queue {
            Ok(before) => held.rewritten(&before, &before.clone().acted(patch)).take(then),
            Err(failure) => {
                Rewriting { write: None, unlock: held.unlock, commits: Vec::new(), patched: Err(failure), then }
            }
        }
    }
}

impl<K: Edge<Applied>> State for Rewriting<K>
where
    K::Next: Driven,
{
    type Next = K::Next;

    fn next(self, Both(wrote, Both(unlocked, committed)): <Self::Asks as Request>::Answer) -> K::Next {
        let Rewriting { patched, then, .. } = self;
        let released = wrote.into_iter().chain(unlocked).collect::<Result<Vec<Written>, Refusal>>();
        let queued = patched.and(released.map(|_released| ()).map_err(Failure::Unqueued));
        let stored = committed.into_iter().collect::<Result<Vec<_>, Refusal>>().map(|_stored| ());
        then.take(Applied { queued, stored })
    }
}
