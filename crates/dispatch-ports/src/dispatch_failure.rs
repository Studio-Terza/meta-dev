use std::io;

#[derive(Debug, thiserror::Error)]
#[error("cannot run {program}: {source}")]
pub struct DispatchFailure {
    program: String,
    source: io::Error,
}

impl DispatchFailure {
    pub(crate) fn of(program: &str) -> impl Fn(io::Error) -> DispatchFailure {
        |source| DispatchFailure { program: program.to_owned(), source }
    }
}
