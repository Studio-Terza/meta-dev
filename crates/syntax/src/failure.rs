use dispatch_ports::Unanswered;
use file_ports::{FileFailure, Line, Location};
use json_ports::JsonFailure;

#[derive(Debug, thiserror::Error)]
pub enum Failure {
    #[error("cargo names no workspace: {0}")]
    Unanswered(#[from] Unanswered),
    #[error("what cargo or rust-analyzer says of the workspace does not read: {0}")]
    Unspoken(#[from] JsonFailure),
    #[error("cannot read {0}")]
    Unread(#[from] FileFailure),
    #[error("cannot parse {path}:{line}: {source}", path = path.display())]
    Parse { path: Location, line: Line, source: syn::Error },
    #[error("{} is in no package of the workspace", .0.display())]
    Homeless(Location),
}
