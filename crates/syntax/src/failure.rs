use file_ports::Location;
use thread_ports::Unthreaded;
use workspace::Unfound;

use crate::cited::{Behaviour, Named};
use crate::parsed::Misread;

#[derive(Debug, thiserror::Error)]
pub(crate) enum Failure {
    #[error(transparent)]
    Found(#[from] Unfound),
    #[error("cannot parse {path}:{source}")]
    Parse { path: Location, source: Misread },
    #[error("{path}: the audit cites {item}, which no item there is named")]
    Unplaced { path: Location, item: Named },
    #[error("an audit proposal merges into {into}, which no audit abstraction is named")]
    Unnamed { into: Named },
    #[error("an audit proposal into {into} covers \"{behaviour}\", which {into} does not list")]
    Uncovered { into: Named, behaviour: Behaviour },
    #[error("cannot start the lint threads: {0}")]
    Threads(#[from] Unthreaded),
}
