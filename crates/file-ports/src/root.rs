use std::path::PathBuf;

use invariants::Ignoring;

use crate::Location;
use crate::ignored::Ignored;

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Root(PathBuf);

impl Root {
    #[must_use]
    pub fn joined(&self, below: &Location) -> Location {
        Location::from(self.0.join(below))
    }

    #[must_use]
    pub fn below(&self, folder: &Location) -> Root {
        Root(self.0.join(folder))
    }

    #[must_use]
    pub fn relative(&self, path: &Location) -> Location {
        path.strip_prefix(&Location::from(self)).ignoring(Ignored::Outside).unwrap_or_else(|| path.clone())
    }
}

impl From<Location> for Root {
    fn from(path: Location) -> Root {
        Root(PathBuf::from(path.as_os_str()))
    }
}

impl From<&Root> for Location {
    fn from(root: &Root) -> Location {
        Location::from(root.0.clone())
    }
}
