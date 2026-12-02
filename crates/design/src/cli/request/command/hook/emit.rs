use file_ports::Text;
use machine::{Commit, Driven, Edge, Lock, Next, Patch, Read, Refusal, Unlock, Write, Written, steps};
use toml_ports::Toml;

use crate::cli::failure::Failure;
use crate::cli::request::{Place, Queue, QueuePatch};

#[derive(Debug, Default)]
pub struct Emitted {
    queue: Option<Patched>,
    commits: Vec<Commit>,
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

#[steps]
impl Emitted {
    pub fn new(queue: Option<Patched>, commits: Vec<Commit>) -> Emitted {
        Emitted { queue, commits: commits.into_iter().filter(|commit| !commit.statements().is_empty()).collect() }
    }

    pub fn applied<K: Edge<Applied>>(self, then: K) -> Applying<K>
    where
        K::Next: Driven,
    {
        let Emitted { queue, commits } = self;
        match queue.filter(|patched| patched.patch != QueuePatch::default()) {
            Some(Patched { file, patch }) => {
                let (lock, read) = (Lock(file.file()), Read(file.file()));
                Applying::Rereading(Rereading { lock, read, file, patch, commits, then })
            }
            None => Applying::Rewriting(Rewriting { write: None, unlock: None, commits, patched: Ok(()), then }),
        }
    }

    #[asks(lock: Lock, read: Read)]
    pub fn rereading<K: Edge<Applied>>(
        file: &Place,
        patch: QueuePatch,
        commits: Vec<Commit>,
        then: K,
        locked: Result<Written, Refusal>,
        read: Result<Text, Refusal>,
    ) -> Rewriting<K>
    where
        K::Next: Driven,
    {
        let unlock = locked.is_ok().then(|| Unlock(file.file()));
        let rewritten = locked.map_err(Failure::Unqueued).and_then(|_locked| {
            let queue = Queue::heard(read)?;
            let patched = queue.clone().acted(patch);
            let text = Toml::written(&patched).map_err(Failure::Unwritten)?;
            Ok((patched != queue).then(|| Write(file.file(), Text::new(text))))
        });
        match rewritten {
            Ok(write) => Rewriting { write, unlock, commits, patched: Ok(()), then },
            Err(failure) => Rewriting { write: None, unlock, commits, patched: Err(failure), then },
        }
    }

    #[asks(write: Option<Write>, unlock: Option<Unlock>, commits: Vec<Commit>)]
    pub fn rewriting<K: Edge<Applied>>(
        patched: Result<(), Failure>,
        then: K,
        wrote: Option<Result<Written, Refusal>>,
        unlocked: Option<Result<Written, Refusal>>,
        committed: Vec<Result<store_ports::Written, Refusal>>,
    ) -> K::Next
    where
        K::Next: Driven,
    {
        let released = wrote.into_iter().chain(unlocked).collect::<Result<Vec<Written>, Refusal>>();
        let queued = patched.and(released.map(|_released| ()).map_err(Failure::Unqueued));
        let stored = committed.into_iter().collect::<Result<Vec<_>, Refusal>>().map(|_stored| ());
        then.take(Applied { queued, stored })
    }
}
