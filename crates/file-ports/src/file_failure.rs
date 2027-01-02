use std::io;

use crate::Location;

#[derive(Debug, thiserror::Error)]
#[error("{}: {source}", .path.display())]
pub struct FileFailure {
    path: Location,
    source: io::Error,
}

impl FileFailure {
    pub(crate) fn at(path: &Location) -> impl Fn(io::Error) -> FileFailure {
        |source| FileFailure { path: path.clone(), source }
    }
}
