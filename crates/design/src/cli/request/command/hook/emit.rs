use file_ports::Text;
use machine::{Commit, Driven, Edge, Lock, Next, Patch, Read, Refusal, State, Unlock, Write, Written};
use toml_ports::Toml;

use crate::cli::failure::Failure;
use crate::cli::request::{Place, Queue, QueuePatch};

#[derive(Debug, Default)]
pub struct Emitted {
    queue: Option<(Place, QueuePatch)>,
    commits: Vec<Commit>,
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

#[derive(State, Debug)]
#[state(to = Rewriting<K>, by = Rereading::reread)]
pub struct Rereading<K: Edge<Applied>>
where
    K::Next: Driven,
{
    #[asks]
    asks: (Lock, Read),
    file: Place,
    patch: QueuePatch,
    commits: Vec<Commit>,
    then: K,
}

#[derive(State, Debug)]
#[state(to = K::Next, by = Rewriting::rewritten)]
pub struct Rewriting<K: Edge<Applied>>
where
    K::Next: Driven,
{
    #[asks]
    asks: (Option<Write>, Option<Unlock>, Vec<Commit>),
    queued: Result<(), Failure>,
    then: K,
}

impl Emitted {
    pub fn new(queue: Option<(Place, QueuePatch)>, commits: Vec<Commit>) -> Emitted {
        Emitted { queue, commits: commits.into_iter().filter(|commit| !commit.statements().is_empty()).collect() }
    }

    pub fn applied<K: Edge<Applied>>(self, then: K) -> Applying<K>
    where
        K::Next: Driven,
    {
        let Emitted { queue, commits } = self;
        match queue.filter(|(_file, patch)| *patch != QueuePatch::default()) {
            Some((file, patch)) => {
                let asks = (Lock(file.file()), Read(file.file()));
                Applying::Rereading(Rereading { asks, file, patch, commits, then })
            }
            None => Applying::Rewriting(Rewriting { asks: (None, None, commits), queued: Ok(()), then }),
        }
    }
}

impl<K: Edge<Applied>> Rereading<K>
where
    K::Next: Driven,
{
    fn reread(self, (locked, read): (Result<Written, Refusal>, Result<Text, Refusal>)) -> Rewriting<K> {
        let Rereading { file, patch, commits, then, .. } = self;
        let unlock = locked.is_ok().then(|| Unlock(file.file()));
        let rewritten = locked.map_err(Failure::Unqueued).and_then(|_locked| {
            let queue = Queue::heard(read)?;
            let patched = queue.clone().acted(patch);
            let text = Toml::written(&patched).map_err(Failure::Unwritten)?;
            Ok((patched != queue).then(|| Write(file.file(), Text::new(text))))
        });
        match rewritten {
            Ok(write) => Rewriting { asks: (write, unlock, commits), queued: Ok(()), then },
            Err(failure) => Rewriting { asks: (None, unlock, commits), queued: Err(failure), then },
        }
    }
}

impl<K: Edge<Applied>> Rewriting<K>
where
    K::Next: Driven,
{
    fn rewritten(
        self,
        (wrote, unlocked, stored): (
            Option<Result<Written, Refusal>>,
            Option<Result<Written, Refusal>>,
            Vec<Result<store_ports::Written, Refusal>>,
        ),
    ) -> K::Next {
        let released = wrote.into_iter().chain(unlocked).collect::<Result<Vec<Written>, Refusal>>();
        let queued = self.queued.and(released.map(|_released| ()).map_err(Failure::Unqueued));
        let stored = stored.into_iter().collect::<Result<Vec<_>, Refusal>>().map(|_stored| ());
        self.then.take(Applied { queued, stored })
    }
}
