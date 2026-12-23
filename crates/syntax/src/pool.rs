use rayon::ThreadPoolBuilder;

use crate::failure::Failure;

#[derive(Debug)]
pub(crate) struct Pool;

impl Pool {
    pub(crate) fn installed<Made: Send>(work: impl FnOnce() -> Made + Send) -> Result<Made, Failure> {
        let built = ThreadPoolBuilder::new().stack_size(256 * 1024 * 1024).build();
        Ok(built.map_err(|unbuilt| Failure::Threads(unbuilt.into()))?.install(work))
    }
}
