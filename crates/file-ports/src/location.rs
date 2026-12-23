use std::ffi::OsString;
use std::path::{self, Component, Path, PathBuf};

use pipeline::{Stepping, Walk};

use crate::Text;

#[derive(
    derive_more::Display,
    serde::Deserialize,
    serde::Serialize,
    Clone,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
)]
#[display("{}", _0.display())]
#[serde(transparent)]
pub struct Location(PathBuf);

#[derive(Debug, thiserror::Error)]
#[error("the path is not inside the base")]
pub struct Outside(#[from] path::StripPrefixError);

#[derive(derive_more::Display, Clone, Debug, PartialEq, Eq)]
pub enum Part {
    #[display("/")]
    Root,
    #[display(".")]
    Current,
    #[display("..")]
    Up,
    Named(Location),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rooting {
    Absolute,
    Relative,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Naming {
    Whole,
    Stem,
    Extension,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sight {
    Plain,
    Dotted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Renaming {
    Extension(Text),
    AddedExtension(Text),
    Suffix(Text),
}

impl Location {
    #[must_use]
    pub fn join(&self, more: impl Into<Location>) -> Location {
        Location(self.0.join(more.into().0))
    }

    #[must_use]
    pub fn parent(&self) -> Option<Location> {
        self.0.parent().map(Location::from)
    }

    #[must_use]
    pub fn name(&self, naming: Naming) -> Option<Location> {
        let named = match naming {
            Naming::Whole => self.0.file_name(),
            Naming::Stem => self.0.file_stem(),
            Naming::Extension => self.0.extension(),
        };
        named.map(|name| Location(PathBuf::from(name)))
    }

    #[must_use]
    pub fn renamed(&self, renaming: &Renaming) -> Location {
        match renaming {
            Renaming::Extension(extension) => Location(self.0.with_extension(extension.as_ref())),
            Renaming::AddedExtension(extension) => Location(self.0.with_added_extension(extension.as_ref())),
            Renaming::Suffix(suffix) => {
                let pieces = [self.0.as_os_str(), suffix.as_ref().as_ref()];
                Location(PathBuf::from(pieces.into_iter().collect::<OsString>()))
            }
        }
    }

    pub fn components(&self) -> impl Iterator<Item = Part> {
        self.0.components().map(Part::from)
    }

    pub fn ancestors(&self) -> impl Iterator<Item = Location> {
        self.0.ancestors().map(Location::from)
    }

    pub fn strip_prefix(&self, base: &Location) -> Result<Location, Outside> {
        self.0.strip_prefix(&base.0).map(Location::from).map_err(Outside::from)
    }

    #[must_use]
    pub fn rooting(&self) -> Rooting {
        if self.0.is_absolute() { Rooting::Absolute } else { Rooting::Relative }
    }

    #[must_use]
    pub fn normalized(&self) -> Location {
        Walk::stepped(Location::default(), self.components())
    }
}

impl Stepping for Location {
    type Item = Part;

    fn stepped(self, part: Part) -> Location {
        match (part, self.components().last()) {
            (Part::Current, _) | (Part::Up, Some(Part::Root)) => self,
            (Part::Up, Some(Part::Named(_))) => self.parent().unwrap_or(self),
            (up @ Part::Up, Some(Part::Up | Part::Current) | None) => self.join(up),
            (named @ (Part::Root | Part::Named(_)), _) => self.join(named),
        }
    }
}

impl From<&Location> for Sight {
    fn from(path: &Location) -> Sight {
        let first = path.0.file_name().and_then(|name| name.as_encoded_bytes().first());
        if first == Some(&b'.') { Sight::Dotted } else { Sight::Plain }
    }
}

impl From<Component<'_>> for Part {
    fn from(component: Component<'_>) -> Part {
        match component {
            Component::Prefix(_) | Component::Normal(_) => Part::Named(Location(PathBuf::from(component.as_os_str()))),
            Component::RootDir => Part::Root,
            Component::CurDir => Part::Current,
            Component::ParentDir => Part::Up,
        }
    }
}

impl From<Part> for Location {
    fn from(part: Part) -> Location {
        match part {
            Part::Named(name) => name,
            spelled @ (Part::Root | Part::Current | Part::Up) => Location(PathBuf::from(spelled.to_string())),
        }
    }
}

impl<Piece: Into<Location>> FromIterator<Piece> for Location {
    fn from_iter<Pieces: IntoIterator<Item = Piece>>(pieces: Pieces) -> Location {
        Location(pieces.into_iter().map(|piece| piece.into().0).collect())
    }
}

impl AsRef<Path> for Location {
    fn as_ref(&self) -> &Path {
        &self.0
    }
}

impl From<&Location> for Location {
    fn from(path: &Location) -> Location {
        path.clone()
    }
}

impl From<&Text> for Location {
    fn from(path: &Text) -> Location {
        Location(PathBuf::from(path.as_ref()))
    }
}

impl From<&str> for Location {
    fn from(path: &str) -> Location {
        Location(PathBuf::from(path))
    }
}

impl From<String> for Location {
    fn from(path: String) -> Location {
        Location(PathBuf::from(path))
    }
}

impl From<OsString> for Location {
    fn from(path: OsString) -> Location {
        Location(PathBuf::from(path))
    }
}

impl From<PathBuf> for Location {
    fn from(path: PathBuf) -> Location {
        Location(path)
    }
}

impl From<&Path> for Location {
    fn from(path: &Path) -> Location {
        Location(path.to_path_buf())
    }
}
