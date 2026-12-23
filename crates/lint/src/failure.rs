use detectors::Unsettled;
use syntax::Unheard;
use thread_ports::Unthreaded;
use workspace::Unfound;

#[derive(Debug, thiserror::Error)]
pub(crate) enum Failure {
    #[error(transparent)]
    Found(#[from] Unfound),
    #[error(transparent)]
    Heard(#[from] Unheard),
    #[error(transparent)]
    Settled(#[from] Unsettled),
    #[error("cannot start the lint threads: {0}")]
    Threads(#[from] Unthreaded),
}
