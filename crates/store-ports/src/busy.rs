use file_ports::{FileFailure, Location};

#[derive(Debug, thiserror::Error)]
pub enum Busy {
    #[error("the store lock {0:?} is held by another ingest; wait for it to finish, then run again")]
    Taken(Location),
    #[error("the in-memory store is locked by another holder; end that hold first")]
    Claimed,
    #[error("cannot open the store lock {path:?}: {source}")]
    Unopened { path: Location, source: FileFailure },
}
