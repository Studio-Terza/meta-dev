use rayon::prelude::*;
use rayon::{ThreadPoolBuildError, ThreadPoolBuilder, join};

#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub struct Unthreaded(#[from] ThreadPoolBuildError);

#[derive(Clone, Copy, Debug)]
pub struct Threads;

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
        Ok(ThreadPoolBuilder::new().stack_size(256 * 1024 * 1024).build()?.install(work))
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
