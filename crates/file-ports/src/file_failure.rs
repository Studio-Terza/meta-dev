use std::io;

#[derive(Debug, thiserror::Error)]
pub enum FileFailure {
    #[error("{0}")]
    Missing(io::Error),
    #[error("{0}")]
    Failed(io::Error),
}

impl FileFailure {
    #[must_use]
    pub fn kind(&self) -> io::ErrorKind {
        match self {
            FileFailure::Missing(source) | FileFailure::Failed(source) => source.kind(),
        }
    }
}

impl From<io::Error> for FileFailure {
    fn from(source: io::Error) -> FileFailure {
        match source.kind() {
            io::ErrorKind::NotFound => FileFailure::Missing(source),
            _ => FileFailure::Failed(source),
        }
    }
}
