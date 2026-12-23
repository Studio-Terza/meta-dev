use file_ports::Text;
use machine::{Commit, Driven, Edge, Lock, Patch, Read, Refusal, Unlock, Write, Written};
use machine_derive::{Driven, State};
use store_ports::Written as Stored;
use toml_ports::Toml;

use crate::cli::failure::Failure;
use crate::cli::request::{Place, Queue};

#[derive(Debug, Default)]
pub struct Emitted {
    rewrite: Option<Rewrite>,
    commits: Vec<Commit>,
}

#[derive(Debug)]
struct Rewrite {
    write: Option<Write>,
    unlock: Option<Unlock>,
    patched: Result<Vec<Written>, Failure>,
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
    pub patch: <Queue as Patch>::Patch,
}

#[derive(Debug)]
pub struct Applied {
    pub queued: Result<Vec<Written>, Failure>,
    pub stored: Result<Vec<Stored>, Refusal>,
}

#[derive(Driven, Debug)]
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
                let write = text.map(|toml| Write(file.file(), toml));
                Rewrite { write, unlock, patched: Ok(Vec::new()) }
            }
            Err(failure) => Rewrite { write: None, unlock, patched: Err(Failure::Unwritten(failure)) },
        };
        Emitted { rewrite: Some(rewrite), commits: Vec::new() }
    }

    pub fn released(held: Option<Locked>) -> Emitted {
        let rewrite = held.map(|Locked { unlock, .. }| Rewrite { write: None, unlock, patched: Ok(Vec::new()) });
        Emitted { rewrite, commits: Vec::new() }
    }
}

#[derive(State, Debug)]
#[state(Next = Rewriting<K>, by = Emitted::rereading)]
pub struct Rereading<K: Edge<Applied>>
where
    K::Next: Driven,
{
    #[asks]
    lock: Lock,
    #[asks]
    read: Read,
    file: Place,
    patch: <Queue as Patch>::Patch,
    commits: Vec<Commit>,
    then: K,
}

#[derive(State, Debug)]
#[state(Next = K::Next, by = Emitted::rewriting)]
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
    patched: Result<Vec<Written>, Failure>,
    then: K,
}

impl Emitted {
    pub fn committed(self, commits: Vec<Commit>) -> Emitted {
        Emitted { commits: commits.into_iter().filter(|commit| !commit.statements().is_empty()).collect(), ..self }
    }

    pub fn patched<K: Edge<Applied>>(queue: Option<Patched>, commits: Vec<Commit>, then: K) -> Applying<K>
    where
        K::Next: Driven,
    {
        match queue.filter(|patched| patched.patch != <Queue as Patch>::Patch::default()) {
            Some(Patched { file, patch }) => {
                let (lock, read) = (Lock(file.file()), Read(file.file()));
                Applying::Rereading(Rereading { lock, read, file, patch, commits, then })
            }
            None => Applying::Rewriting(Emitted::default().committed(commits).applied(then)),
        }
    }

    pub fn applied<K: Edge<Applied>>(self, then: K) -> Rewriting<K>
    where
        K::Next: Driven,
    {
        let Emitted { rewrite, commits } = self;
        match rewrite {
            Some(Rewrite { write, unlock, patched }) => Rewriting { write, unlock, commits, patched, then },
            None => Rewriting { write: None, unlock: None, commits, patched: Ok(Vec::new()), then },
        }
    }

    pub fn rereading<K: Edge<Applied>>(
        state: Rereading<K>,
        locked: Result<Written, Refusal>,
        read: Result<Text, Refusal>,
    ) -> Rewriting<K>
    where
        K::Next: Driven,
    {
        let Rereading { file, patch, commits, then, .. } = state;
        let Taken { locked: held, queue } = Locked::held(file, locked, read);
        match queue {
            Ok(before) => held.rewritten(&before, &before.clone().acted(patch)).committed(commits).applied(then),
            Err(failure) => {
                let kept = Emitted::default().committed(commits).commits;
                Rewriting { write: None, unlock: held.unlock, commits: kept, patched: Err(failure), then }
            }
        }
    }

    pub fn rewriting<K: Edge<Applied>>(
        state: Rewriting<K>,
        wrote: Option<Result<Written, Refusal>>,
        unlocked: Option<Result<Written, Refusal>>,
        committed: Vec<Result<Stored, Refusal>>,
    ) -> K::Next
    where
        K::Next: Driven,
    {
        let Rewriting { patched, then, .. } = state;
        let released = wrote.into_iter().chain(unlocked).collect::<Result<Vec<Written>, Refusal>>();
        let queued = patched.and(released.map_err(Failure::Unqueued));
        then.take(Applied { queued, stored: committed.into_iter().collect() })
    }
}
