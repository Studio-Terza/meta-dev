use file_ports::Location;
use workspace::Unfound;

use crate::parsed::Misread;

#[derive(Debug, thiserror::Error)]
pub enum Unheard {
    #[error(transparent)]
    Found(#[from] Unfound),
    #[error("cannot parse {path}:{source}")]
    Parse { path: Location, source: Misread },
}
