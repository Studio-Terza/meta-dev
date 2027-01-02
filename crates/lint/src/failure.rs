use dispatch_ports::{DispatchFailure, Unanswered};
use file_ports::FileFailure;
use json_ports::JsonFailure;
use store_ports::StoreFailure;

#[derive(Debug, thiserror::Error)]
pub enum Failure {
    #[error(transparent)]
    Design(#[from] design::Failure),
    #[error(transparent)]
    Unjudged(#[from] syntax::Failure),
    #[error(transparent)]
    Undispatched(#[from] DispatchFailure),
    #[error("cannot search what git tracks for home directories: {0}")]
    Unsearched(#[from] Unanswered),
    #[error("cannot describe the store's queries: {0}")]
    Undescribed(#[from] StoreFailure),
    #[error("cannot render a cached query: {0}")]
    Unrendered(#[from] JsonFailure),
    #[error("cannot check the query cache: {0}")]
    Unfiled(#[from] FileFailure),
}
