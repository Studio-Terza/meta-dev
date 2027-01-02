use std::io;

#[derive(Debug, thiserror::Error)]
#[error("cannot run {program}: {source}")]
pub struct DispatchFailure {
    pub(crate) program: String,
    pub(crate) source: io::Error,
}
