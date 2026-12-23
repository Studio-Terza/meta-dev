use newtype::Wrapping;
use number_ports::Count;
use rayon::prelude::*;
use rayon::{ThreadPoolBuildError, ThreadPoolBuilder, join};
use toml_derive::Configured;
use toml_ports::{Configured, Unread};

#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct Unpooled(#[from] ThreadPoolBuildError);

#[derive(Debug, thiserror::Error)]
pub enum Unthreaded {
    #[error(transparent)]
    Unpooled(#[from] Unpooled),
    #[error("the stack of a thread does not read as a count of bytes: {0}")]
    Unmeasured(#[from] Unread),
}

#[derive(Clone, Copy, Debug)]
pub struct Threads;

#[derive(Configured, serde::Deserialize, Clone, Copy, Debug)]
#[configured("pool.toml")]
struct Pool {
    stack: Count,
}

pub trait Spread: IntoParallelIterator + Sized {
    fn spread<Made: Send>(self, work: impl Fn(Self::Item) -> Made + Sync + Send) -> Vec<Made> {
        self.into_par_iter().map(work).collect()
    }

    fn sorted(self) -> Vec<Self::Item>
    where
        Self::Item: Ord,
    {
        let mut held: Vec<Self::Item> = self.into_par_iter().collect();
        held.par_sort_unstable();
        held
    }
}

impl<Held: IntoParallelIterator> Spread for Held {}

impl Threads {
    pub fn installed<Made: Send>(work: impl FnOnce() -> Made + Send) -> Result<Made, Unthreaded> {
        let pool = ThreadPoolBuilder::new().stack_size(Pool::configured()?.stack.taken());
        Ok(pool.build().map_err(Unpooled)?.install(work))
    }

    pub fn both<One: Send, Two: Send, Made>(
        one: impl FnOnce() -> One + Send,
        two: impl FnOnce() -> Two + Send,
        made: impl FnOnce(One, Two) -> Made,
    ) -> Made {
        let (first, second) = join(one, two);
        made(first, second)
    }
}
