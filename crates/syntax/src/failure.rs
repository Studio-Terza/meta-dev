use file_ports::Location;
use machine::Refusal;

use crate::cited::{Behaviour, Named};

#[derive(Debug, thiserror::Error)]
pub(crate) enum Failure {
    #[error("cannot read {path}: {source}", path = path.display())]
    Read { path: Location, source: Refusal },
    #[error("cannot parse {path}:{line}: {source}", path = path.display())]
    Parse { path: Location, line: usize, source: syn::Error },
    #[error("cannot parse {path}: {source}", path = path.display())]
    Manifest { path: Location, source: toml_ports::TomlFailure },
    #[error("no Rust sources found under {path}", path = path.display())]
    NoSources { path: Location },
    #[error("{path}: the audit cites {item}, which no item there is named", path = path.display())]
    Unplaced { path: Location, item: Named },
    #[error("an audit proposal merges into {into}, which no audit abstraction is named")]
    Unnamed { into: Named },
    #[error("an audit proposal into {into} covers \"{behaviour}\", which {into} does not list")]
    Uncovered { into: Named, behaviour: Behaviour },
    #[error("cannot start the lint threads: {0}")]
    Threads(rayon::ThreadPoolBuildError),
}
