use file_ports::{FileFailure, Location};
use rayon::ThreadPoolBuildError;
use syn::Error;
use toml_ports::TomlFailure;

use crate::cited::{Behaviour, Named};
use crate::finding::Line;

#[derive(Debug, thiserror::Error)]
pub(crate) enum Failure {
    #[error("cannot read {path}: {source}", path = path.display())]
    Read { path: Location, source: FileFailure },
    #[error("cannot parse {path}:{line}: {source}", path = path.display())]
    Parse { path: Location, line: Line, source: Error },
    #[error("cannot parse {path}: {source}", path = path.display())]
    Manifest { path: Location, source: TomlFailure },
    #[error("no Rust sources found under {path}", path = path.display())]
    NoSources { path: Location },
    #[error("{path}: the audit cites {item}, which no item there is named", path = path.display())]
    Unplaced { path: Location, item: Named },
    #[error("an audit proposal merges into {into}, which no audit abstraction is named")]
    Unnamed { into: Named },
    #[error("an audit proposal into {into} covers \"{behaviour}\", which {into} does not list")]
    Uncovered { into: Named, behaviour: Behaviour },
    #[error("cannot start the lint threads: {0}")]
    Threads(ThreadPoolBuildError),
}
