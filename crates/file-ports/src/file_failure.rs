use std::io;
use std::sync::Arc;

#[derive(Clone, Debug, thiserror::Error)]
#[error(transparent)]
pub struct Fault(Arc<io::Error>);

#[derive(Clone, Debug, thiserror::Error)]
pub enum FileFailure {
    #[error("{0}")]
    Missing(Fault),
    #[error("{0}")]
    Failed(Fault),
}

impl From<io::Error> for Fault {
    fn from(source: io::Error) -> Fault {
        Fault(Arc::new(source))
    }
}

impl From<io::ErrorKind> for FileFailure {
    fn from(kind: io::ErrorKind) -> FileFailure {
        FileFailure::from(io::Error::from(kind))
    }
}

impl From<io::Error> for FileFailure {
    fn from(source: io::Error) -> FileFailure {
        match source.kind() {
            io::ErrorKind::NotFound => FileFailure::Missing(Fault::from(source)),
            _ => FileFailure::Failed(Fault::from(source)),
        }
    }
}
