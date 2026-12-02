use std::borrow::Cow;
use std::ffi::{OsStr, OsString};
use std::fmt;
use std::path::{self, Component, Path, PathBuf};

#[derive(serde::Deserialize, serde::Serialize, Clone, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(transparent)]
pub struct Location(PathBuf);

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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Renaming<'part> {
    Extension(&'part str),
    AddedExtension(&'part str),
    Suffix(&'part str),
}

impl Location {
    pub fn new(path: impl Into<OsString>) -> Location {
        Location(PathBuf::from(path.into()))
    }

    #[must_use]
    pub fn join(&self, more: impl AsRef<Path>) -> Location {
        Location(self.0.join(more))
    }

    pub fn push(&mut self, more: impl AsRef<Path>) {
        self.0.push(more);
    }

    #[must_use]
    pub fn parent(&self) -> Option<Location> {
        self.0.parent().map(Location::from)
    }

    #[must_use]
    pub fn name(&self, naming: Naming) -> Option<&OsStr> {
        match naming {
            Naming::Whole => self.0.file_name(),
            Naming::Stem => self.0.file_stem(),
            Naming::Extension => self.0.extension(),
        }
    }

    #[must_use]
    pub fn renamed(&self, renaming: Renaming<'_>) -> Location {
        match renaming {
            Renaming::Extension(extension) => Location(self.0.with_extension(extension)),
            Renaming::AddedExtension(extension) => Location(self.0.with_added_extension(extension)),
            Renaming::Suffix(suffix) => {
                let mut named = self.0.clone().into_os_string();
                named.push(suffix);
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
        Location(self.0.components().fold(PathBuf::new(), |resolved, component| match component {
            Component::ParentDir => match (resolved.file_name(), resolved.has_root()) {
                (Some(_named), _) => resolved.parent().map(Path::to_path_buf).unwrap_or(resolved),
                (None, true) => resolved,
                (None, false) => resolved.join(component),
            },
            Component::CurDir => resolved,
            Component::Prefix(_) | Component::RootDir | Component::Normal(_) => resolved.join(component),
        }))
    }

    #[must_use]
    pub fn display(&self) -> path::Display<'_> {
        self.0.display()
    }

    #[must_use]
    pub fn to_str(&self) -> Option<&str> {
        self.0.to_str()
    }

    #[must_use]
    pub fn to_string_lossy(&self) -> Cow<'_, str> {
        self.0.to_string_lossy()
    }

    #[must_use]
    pub fn as_os_str(&self) -> &OsStr {
        self.0.as_os_str()
    }
}

impl<'location> Part<'location> {
    #[must_use]
    pub fn as_os_str(self) -> &'location OsStr {
        match self {
            Part::Root => OsStr::new("/"),
            Part::Current => OsStr::new("."),
            Part::Up => OsStr::new(".."),
            Part::Named(name) => name,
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

impl AsRef<OsStr> for Part<'_> {
    fn as_ref(&self) -> &OsStr {
        Part::as_os_str(*self)
    }
}

impl<Piece: AsRef<OsStr>> FromIterator<Piece> for Location {
    fn from_iter<I: IntoIterator<Item = Piece>>(pieces: I) -> Location {
        Location(pieces.into_iter().map(|piece| PathBuf::from(piece.as_ref())).collect())
    }
}

impl fmt::Debug for Location {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(&self.0, formatter)
    }
}

impl AsRef<Path> for Location {
    fn as_ref(&self) -> &Path {
        &self.0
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
