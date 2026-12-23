use file_ports::{FileFailure, Location};
use rayon::ThreadPoolBuildError;
use toml_ports::Unread;

use crate::cited::{Behaviour, Named};
use crate::parsed::Misread;

#[derive(Debug, thiserror::Error)]
pub(crate) enum Failure {
    #[error("cannot read {path}: {source}")]
    Read { path: Location, source: FileFailure },
    #[error("cannot parse {path}:{source}")]
    Parse { path: Location, source: Misread },
    #[error("cannot parse {path}: {source}")]
    Manifest { path: Location, source: Unread },
    #[error("no Rust sources found under {path}")]
    NoSources { path: Location },
    #[error("{path}: the audit cites {item}, which no item there is named")]
    Unplaced { path: Location, item: Named },
    #[error("an audit proposal merges into {into}, which no audit abstraction is named")]
    Unnamed { into: Named },
    #[error("an audit proposal into {into} covers \"{behaviour}\", which {into} does not list")]
    Uncovered { into: Named, behaviour: Behaviour },
    #[error("cannot start the lint threads: {0}")]
    Threads(Unthreaded),
}

#[derive(Debug, thiserror::Error)]
#[error(transparent)]
pub(crate) struct Unthreaded(#[from] ThreadPoolBuildError);
