use file_ports::{FileFailure, Location};
use json_ports::JsonFailure;

#[derive(Debug, thiserror::Error)]
pub enum Unexpanded {
    #[error("no {0} in any .sqlx above this crate; regenerate the query cache with design lint --record-queries")]
    Uncached(Location),
    #[error("cannot read the cached query {path}: {source}")]
    Unread { path: Location, source: FileFailure },
    #[error("cannot parse the cached query {path}: {source}")]
    Unparsed { path: Location, source: JsonFailure },
    #[error("the query takes {wanted} parameters but {given} are bound")]
    Unbound { wanted: usize, given: usize },
}
