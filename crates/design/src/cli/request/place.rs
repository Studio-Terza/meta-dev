use std::fmt;

use console_ports::Shown;
use file_ports::{Location, Naming, Renaming, Rooting};
use invariants::Ignoring;
use machine::File;
use newtype_derive::{Deserialize, Newtype, Serialize};

use super::ignored::Ignored;

#[derive(Newtype, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place(Location);

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Given(Location);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    Toml,
    Other,
}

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
    pub fn named(&self, naming: Naming) -> Option<Given> {
        self.0.name(naming).map(|part| Given(Location::new(part)))
    }

    #[must_use]
    pub fn format(&self) -> Format {
        match self.0.name(Naming::Extension) {
            Some(extension) if extension == Given::SPEC => Format::Toml,
            Some(_) | None => Format::Other,
        }
    }

    #[must_use]
    pub fn parent(&self) -> Option<Place> {
        self.0.parent().map(Place)
    }
}

impl Place {
    pub fn at<Held>(&self, built: impl FnOnce(Location) -> Held) -> Held {
        built(self.0.clone())
    }

    #[must_use]
    pub fn file(&self) -> File {
        File::new(self.0.clone())
    }

    #[must_use]
    pub fn ancestors(&self) -> Vec<Place> {
        self.0.ancestors().map(Place).collect()
    }
}

impl Given {
    const SPEC: &'static str = "toml";

    pub fn at<Held>(&self, built: impl FnOnce(Location) -> Held) -> Held {
        built(self.0.clone())
    }

    #[must_use]
    pub fn shown(&self) -> Shown {
        Shown::said(self.0.display())
    }

    #[must_use]
    pub fn inside(&self, path: &Location) -> Option<Given> {
        path.strip_prefix(&self.0).ignoring(Ignored::Outside).map(Given)
    }

    #[must_use]
    pub fn absolute(&self) -> Option<Place> {
        match self.0.rooting() {
            Rooting::Absolute => Some(Place(self.0.clone())),
            Rooting::Relative => None,
        }
    }

    #[must_use]
    pub fn spec(&self, project: &impl fmt::Display) -> Given {
        Given(self.0.join(project.to_string()).renamed(Renaming::Extension(Given::SPEC)))
    }
}
