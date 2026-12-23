use std::convert::Infallible;

use number_ports::Unnumbered;

use crate::Cause;

#[derive(Debug, thiserror::Error)]
pub enum ColumnFailure {
    #[error("a stored number does not fit its column's type: {0}")]
    Unfit(#[from] Unnumbered),
    #[error("a stored spelling names nothing of its column's type: {0}")]
    Misspelled(#[source] Cause),
    #[error("a stored column its row needs is null")]
    Absent,
    #[error("a stored value is not of its column's storage type")]
    Mistyped,
    #[error("a stored value fails its column type's check: {0}")]
    Refused(#[source] Cause),
}

impl From<Infallible> for ColumnFailure {
    fn from(never: Infallible) -> ColumnFailure {
        match never {}
    }
}
