use std::fmt;

use file_ports::{Location, Naming, Renaming};
use invariants::Ignoring;
use newtype::{Deserialize, Newtype, Serialize};

use super::ignored::Ignored;

#[derive(Newtype, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place(Location);

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Given(Location);

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Root(Location);

impl Root {
    #[must_use]
    pub fn of(place: &Place) -> Root {
        Root(place.0.clone())
    }

    #[must_use]
    pub fn placed(&self) -> Place {
        Place(self.0.clone())
    }

    #[must_use]
    pub fn joined(&self, below: &Given) -> Place {
        Place(self.0.join(&below.0))
    }
}

impl Place {
    #[must_use]
    pub fn joined(&self, below: &Given) -> Place {
        Place(self.0.join(&below.0))
    }

    #[must_use]
    pub fn normalised(&self) -> Place {
        Place(self.0.normalized())
    }

    #[must_use]
    pub fn rendered(&self, home: &Place) -> Given {
        Given(self.0.strip_prefix(&home.0).ignoring(Ignored::Outside).unwrap_or_else(|| self.0.clone()))
    }

    #[must_use]
    pub fn spec_file(&self) -> Option<&Place> {
        self.0.name(Naming::Extension).filter(|extension| *extension == Given::SPEC).map(|_spec| self)
    }

    #[must_use]
    pub fn under(&self, root: &Place) -> Option<&Place> {
        self.0.under(&root.0).map(|_under| self)
    }

    #[must_use]
    pub fn parent(&self) -> Option<Place> {
        self.0.parent().map(Place)
    }
}

impl Place {
    #[must_use]
    pub fn file(&self) -> machine::File {
        machine::File::new(self.0.clone())
    }

    #[must_use]
    pub fn ancestors(&self) -> Vec<Place> {
        self.0.ancestors().map(Place).collect()
    }
}

impl Given {
    const SPEC: &'static str = "toml";

    #[must_use]
    pub fn absolute(&self) -> Option<Place> {
        self.0.absolute().map(|absolute| Place(absolute.clone()))
    }

    #[must_use]
    pub fn spec(&self, project: &impl fmt::Display) -> Given {
        Given(self.0.join(project.to_string()).renamed(Renaming::Extension(Given::SPEC)))
    }
}
