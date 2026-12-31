use std::path::PathBuf;

use invariants::Ignoring;

use super::Location;
use crate::ignored::Ignored;

#[derive(serde::Deserialize, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[serde(transparent)]
pub struct Root(PathBuf);

impl Root {
    #[must_use]
    pub fn joined(&self, below: &Location) -> Location {
        Location(self.0.join(&below.0))
    }

    #[must_use]
    pub fn below(&self, folder: &Location) -> Root {
        Root(self.0.join(&folder.0))
    }

    #[must_use]
    pub fn relative(&self, path: &Location) -> Location {
        path.strip_prefix(&Location::from(self)).ignoring(Ignored::Outside).unwrap_or_else(|| path.clone())
    }
}

impl From<Location> for Root {
    fn from(path: Location) -> Root {
        Root(path.0)
    }
}

impl From<&Root> for Location {
    fn from(root: &Root) -> Location {
        Location(root.0.clone())
    }
}
