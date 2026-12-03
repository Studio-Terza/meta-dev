use digest_ports::{Digested, Hex};
use file_ports::{FileFailure, Location};
use json_ports::JsonFailure;

#[derive(Debug)]
pub struct CacheFile(String);

#[derive(Debug, thiserror::Error)]
pub enum Unexpanded {
    #[error(
        "no query-{}.json in any .sqlx above this crate; regenerate the query cache with design lint --record-queries",
        .0.0
    )]
    Uncached(CacheFile),
    #[error("cannot read the cached query {}: {source}", path.display())]
    Unread { path: Location, source: FileFailure },
    #[error("cannot parse the cached query {}: {source}", path.display())]
    Unparsed { path: Location, source: JsonFailure },
    #[error("the query takes {wanted} parameters but {given} are bound")]
    Unbound { wanted: usize, given: usize },
}

impl From<&str> for CacheFile {
    fn from(sql: &str) -> CacheFile {
        CacheFile(Hex::encoded(Digested::of(sql.as_bytes()).bytes()))
    }
}

impl CacheFile {
    #[must_use]
    pub fn located(&self, directory: &str) -> Location {
        Location::from(directory).join(format!("query-{}.json", self.0))
    }
}
