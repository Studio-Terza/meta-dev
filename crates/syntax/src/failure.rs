use dispatch_ports::{Complained, DispatchFailure};
use file_ports::{FileFailure, Line, Location};
use json_ports::JsonFailure;

#[derive(Debug, thiserror::Error)]
pub enum Failure {
    #[error("cannot ask cargo for the workspace: {0}")]
    Unasked(#[from] DispatchFailure),
    #[error("cargo names no workspace: {0}")]
    Refused(Complained),
    #[error("cargo did not name the workspace in time")]
    Overdue,
    #[error("what cargo or rust-analyzer says of the workspace does not read: {0}")]
    Unspoken(#[from] JsonFailure),
    #[error("cannot read {path}: {source}", path = path.display())]
    Unread { path: Location, source: FileFailure },
    #[error("cannot parse {path}:{line}: {source}", path = path.display())]
    Parse { path: Location, line: Line, source: syn::Error },
    #[error("{} is in no package of the workspace", .0.display())]
    Homeless(Location),
}
