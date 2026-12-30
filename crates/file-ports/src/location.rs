mod disk;
mod root;

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::path::{self, Component, Path, PathBuf};
use std::str::FromStr;

use invariants::Ignoring;
use json_ports::{Ours, Provenance};
use pipeline::{Frontier, Walk, Walked};

use crate::ignored::Ignored;

pub use disk::Disk;
pub use root::Root;

#[derive(serde::Deserialize, serde::Serialize, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(transparent)]
pub struct Location(PathBuf);

impl Provenance for Location {
    type Origin = Ours;
}

pub trait Placed {
    type Found;

    fn placed(self, at: &Path) -> Self::Found;
}

#[derive(Debug, thiserror::Error)]
#[error("the path is not inside the base")]
pub struct Outside(#[from] path::StripPrefixError);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part<'location> {
    Root,
    Current,
    Up,
    Named(&'location OsStr),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Naming {
    Whole,
    Stem,
    Extension,
    Path,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Renaming<'part> {
    Extension(&'part str),
    AddedExtension(&'part str),
    Suffix(&'part str),
}

impl Location {
    const HIDDEN: u8 = b'.';

    pub fn new(path: impl Into<OsString>) -> Location {
        Location(PathBuf::from(path.into()))
    }

    pub fn place<Placing: Placed>(&self, placing: Placing) -> Placing::Found {
        placing.placed(&self.0)
    }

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
            Naming::Path => Some(self.0.as_os_str()),
        };
        named.map(Location::new)
    }

    #[must_use]
    pub fn called<Held: FromStr + Provenance>(&self, naming: Naming) -> Option<Held> {
        self.name(naming)?.0.to_str()?.parse().ignoring(Ignored::Unnamed)
    }

    #[must_use]
    pub fn hidden(&self) -> Option<&Location> {
        let marked = |name: &&OsStr| name.as_encoded_bytes().first() == Some(&Location::HIDDEN);
        self.0.file_name().filter(marked).map(|_name| self)
    }

    #[must_use]
    pub fn renamed(&self, renaming: Renaming<'_>) -> Location {
        match renaming {
            Renaming::Extension(extension) => Location(self.0.with_extension(extension)),
            Renaming::AddedExtension(extension) => Location(self.0.with_added_extension(extension)),
            Renaming::Suffix(suffix) => {
                let named: OsString = [self.0.as_os_str(), OsStr::new(suffix)].into_iter().collect();
                Location::from(named)
            }
        }
    }

    pub fn components(&self) -> impl Iterator<Item = Part<'_>> {
        self.0.components().map(Part::from)
    }

    pub fn ancestors(&self) -> impl Iterator<Item = Location> {
        self.0.ancestors().map(Location::from)
    }

    pub fn strip_prefix(&self, base: &Location) -> Result<Location, Outside> {
        self.0.strip_prefix(&base.0).map(Location::from).map_err(Outside::from)
    }

    #[must_use]
    pub fn under(&self, base: &Location) -> Option<&Location> {
        Some(self).filter(|path| path.0.starts_with(&base.0))
    }

    #[must_use]
    pub fn absolute(&self) -> Option<&Location> {
        Some(self).filter(|path| path.0.is_absolute())
    }

    #[must_use]
    pub fn normalized(&self) -> Location {
        Location(Walk::walked(Normalizing { resolved: PathBuf::new(), rest: self.0.components() }))
    }

    #[must_use]
    pub fn display(&self) -> path::Display<'_> {
        self.0.display()
    }
}

#[derive(Debug)]
struct Normalizing<'path> {
    resolved: PathBuf,
    rest: path::Components<'path>,
}

impl Frontier for Normalizing<'_> {
    type Reached = PathBuf;

    fn stepped(mut self) -> Walked<Self, PathBuf> {
        match self.rest.next() {
            None => Walked::Reached(self.resolved),
            Some(Component::CurDir) => Walked::Going(self),
            Some(Component::ParentDir) => {
                let up = match (self.resolved.file_name(), self.resolved.has_root()) {
                    (Some(_named), _) => self.resolved.parent().map(Path::to_path_buf),
                    (None, true) => None,
                    (None, false) => Some(self.resolved.join(Component::ParentDir)),
                };
                Walked::Going(Normalizing { resolved: up.unwrap_or(self.resolved), rest: self.rest })
            }
            Some(named @ (Component::Prefix(_) | Component::RootDir | Component::Normal(_))) => {
                let joined = self.resolved.join(named);
                Walked::Going(Normalizing { resolved: joined, rest: self.rest })
            }
        }
    }
}

impl<'location> From<Component<'location>> for Part<'location> {
    fn from(component: Component<'location>) -> Part<'location> {
        match component {
            Component::Prefix(prefix) => Part::Named(prefix.as_os_str()),
            Component::RootDir => Part::Root,
            Component::CurDir => Part::Current,
            Component::ParentDir => Part::Up,
            Component::Normal(name) => Part::Named(name),
        }
    }
}

impl fmt::Display for Part<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Part::Root => formatter.write_str("/"),
            Part::Current => formatter.write_str("."),
            Part::Up => formatter.write_str(".."),
            Part::Named(name) => write!(formatter, "{}", name.display()),
        }
    }
}

impl From<Part<'_>> for Location {
    fn from(part: Part<'_>) -> Location {
        match part {
            Part::Root => Location::from("/"),
            Part::Current => Location::from("."),
            Part::Up => Location::from(".."),
            Part::Named(name) => Location(PathBuf::from(name)),
        }
    }
}

impl<Piece: Into<Location>> FromIterator<Piece> for Location {
    fn from_iter<I: IntoIterator<Item = Piece>>(pieces: I) -> Location {
        Location(pieces.into_iter().map(|piece| piece.into().0).collect())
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
