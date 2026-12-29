use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io;

use file_ports::{Bytes, FileFailure, Location, Naming, Root, Text};
use invariants::Ignoring;
use json_ports::Decode;
use syn::Attribute;
use toml_ports::Toml;

use crate::failure::Failure;
use crate::ignored::Ignored;
use crate::model::Attributes;
use crate::workspace::{CrateKind, Listed, Target, Workspace};

#[derive(Debug, Default)]
pub struct Holding {
    texts: BTreeMap<Location, Result<Text, io::ErrorKind>>,
    roots: BTreeMap<Location, Result<Location, io::ErrorKind>>,
}

#[derive(Clone, Copy, Debug)]
pub struct Reads;

#[derive(strum::AsRefStr, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rooted {
    #[strum(serialize = "smells.toml")]
    Smells,
    #[strum(serialize = "audit.toml")]
    Audit,
}

#[derive(Debug)]
pub(crate) struct Tree {
    texts: BTreeMap<Location, Text>,
}

#[derive(Debug)]
pub(crate) struct Site {
    given: Root,
    canonical: Root,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Presence {
    Held,
    Gone,
}

impl Reads {
    pub const MANIFEST: &'static str = "Cargo.toml";
    const BUILD_OUTPUT: &'static str = "target";
    const HIDDEN: u8 = b'.';
    const SOURCE_EXTENSION: &'static str = "rs";

    #[must_use]
    pub fn above(root: &Location) -> Vec<Location> {
        root.ancestors().skip(1).map(|directory| directory.join(Reads::MANIFEST)).collect()
    }

    #[must_use]
    pub fn entered<'path>(directory: &'path Location, manifest: Option<&Location>) -> Option<&'path Location> {
        let name = directory.name(Naming::Whole).unwrap_or_default();
        let hidden = name.as_encoded_bytes().first() == Some(&Reads::HIDDEN);
        let built = manifest.is_some() && name == Reads::BUILD_OUTPUT;
        (!hidden && !built).then_some(directory)
    }

    #[must_use]
    pub fn source(path: &Location) -> Option<&Location> {
        let named = path.name(Naming::Whole) == Some(OsStr::new(Reads::MANIFEST))
            || path.name(Naming::Extension) == Some(OsStr::new(Reads::SOURCE_EXTENSION));
        named.then_some(path)
    }
}

impl From<BTreeMap<Location, Text>> for Holding {
    fn from(texts: BTreeMap<Location, Text>) -> Holding {
        Holding {
            texts: texts.into_iter().map(|(path, text)| (path.normalized(), Ok(text))).collect(),
            ..Holding::default()
        }
    }
}

impl From<BTreeMap<Location, Bytes>> for Holding {
    fn from(held: BTreeMap<Location, Bytes>) -> Holding {
        let decoded = held.into_iter().map(|(path, bytes)| {
            let text = String::from_utf8(bytes.read().to_vec())
                .map(Text::new)
                .map_err(|_undecoded| io::ErrorKind::InvalidData);
            (path.normalized(), text)
        });
        Holding { texts: decoded.collect(), ..Holding::default() }
    }
}

impl Holding {
    #[must_use]
    pub fn added(self, read: BTreeMap<Location, Result<Text, FileFailure>>) -> Holding {
        let texts = read.into_iter().filter_map(|(path, held)| match held {
            Ok(text) => Some((path.normalized(), Ok(text))),
            Err(FileFailure::Missing(_absent)) => None,
            Err(FileFailure::Failed(failure)) => Some((path.normalized(), Err(failure.kind()))),
        });
        Holding { texts: self.texts.into_iter().chain(texts).collect(), ..self }
    }

    #[must_use]
    pub fn rooted(self, given: &Location, canonical: Result<Location, FileFailure>) -> Holding {
        let found = canonical.map_err(|failure| io::Error::from(failure).kind());
        let roots = self.roots.into_iter().chain([(given.normalized(), found)]).collect();
        Holding { roots, ..self }
    }

    #[must_use]
    pub fn text(&self, path: &Location) -> Option<&str> {
        let held = self.texts.get(&path.normalized())?;
        held.as_ref().ignoring(Ignored::Unread).map(Text::read)
    }

    #[must_use]
    pub fn names(&self, directory: &Location) -> Vec<OsString> {
        let inside = self.texts.range(directory.clone()..).map(|(path, _)| path);
        let below = inside.take_while(|path| path.under(directory).is_some());
        let beside = below.filter(|path| path.parent().as_ref() == Some(directory));
        beside.filter_map(|path| path.name(Naming::Whole).map(OsStr::to_owned)).collect()
    }
}

impl Site {
    const CURRENT: &'static str = ".";

    pub(crate) fn of(holding: &Holding, working: &Location, given: &Location) -> Result<Site, Failure> {
        let joined = working.join(given).normalized();
        let below = || {
            let first = holding.texts.range(joined.clone()..).map(|(path, _)| path).next();
            let present = first.filter(|path| path.under(&joined).is_some());
            present.map(|_present| joined.clone()).ok_or(io::ErrorKind::NotFound)
        };
        let found = holding.roots.get(&joined).cloned().unwrap_or_else(below);
        let canonical = found
            .map_err(|kind| Failure::Read { path: given.clone(), source: FileFailure::from(io::Error::from(kind)) })?;
        Ok(Site { given: Root::from(given.clone()), canonical: Root::from(canonical) })
    }

    pub(crate) fn placed(&self, cited: &Location) -> Location {
        self.canonical.joined(cited)
    }

    pub(crate) fn shown(&self, real: &Location) -> Location {
        match real.strip_prefix(&Location::from(&self.canonical)).ignoring(Ignored::Outside) {
            None => real.clone(),
            Some(relative) if self.given == Root::from(Location::from(Site::CURRENT)) => relative,
            Some(relative) => self.given.joined(&relative),
        }
    }

    pub(crate) fn document<Document: Decode + Default>(
        &self,
        holding: &Holding,
        rooted: Rooted,
    ) -> Result<Document, Failure> {
        let path = self.placed(&Location::from(rooted.as_ref()));
        let parsed = holding.text(&path).map(Toml::read);
        parsed
            .unwrap_or_else(|| Ok(Document::default()))
            .map_err(|source| Failure::Manifest { path: self.shown(&path), source })
    }

    pub(crate) fn empty(&self) -> Failure {
        Failure::NoSources { path: Location::from(&self.given) }
    }
}

impl Tree {
    const PATH_ATTRIBUTE: &'static str = "path";

    pub(crate) fn of(holding: &Holding, site: &Site) -> Result<Tree, Failure> {
        let canonical = Location::from(&site.canonical);
        let manifests = Reads::above(&canonical).into_iter();
        let above = manifests.filter_map(|path| {
            let text = Text::new(holding.text(&path)?.to_owned());
            Some((path, text))
        });
        let inside = holding.texts.range(canonical.clone()..);
        let below = inside
            .take_while(|(path, _)| path.under(&canonical).is_some())
            .filter(|(path, _)| Tree::kept(holding, &canonical, path).is_some());
        let reads = below.map(|(path, held)| match held {
            Ok(text) => Ok((path.clone(), text.clone())),
            Err(kind) => {
                Err(Failure::Read { path: site.shown(path), source: FileFailure::Failed(io::Error::from(*kind)) })
            }
        });
        let read = reads.collect::<Result<Vec<(Location, Text)>, Failure>>()?;
        Ok(Tree { texts: above.chain(read).collect() })
    }

    fn kept<'path>(holding: &Holding, top: &Location, path: &'path Location) -> Option<&'path Location> {
        let directories = path.ancestors().skip(1).take_while(|directory| directory.under(top).is_some());
        let inside: Vec<Location> = directories.filter(|directory| directory != top).collect();
        let entered = |directory: &Location| {
            let beside = directory.parent().map(|parent| parent.join(Reads::MANIFEST));
            let manifest = beside.filter(|manifest| holding.text(manifest).is_some());
            Reads::entered(directory, manifest.as_ref()).is_some()
        };
        Reads::source(path).filter(|source| *source != top && inside.iter().all(entered))
    }

    pub(crate) fn text(&self, path: &Location) -> Option<&str> {
        self.texts.get(path).map(Text::read)
    }

    pub(crate) fn presence(&self, place: &Location) -> Presence {
        let first = self.texts.range(place.clone()..).map(|(path, _)| path).next();
        first.filter(|path| path.under(place).is_some()).map_or(Presence::Gone, |_path| Presence::Held)
    }

    pub(crate) fn targets(&self, folder: &Location, kind: CrateKind) -> Vec<Target> {
        let inside = self.texts.range(folder.clone()..).map(|(path, _)| path);
        let below = inside.take_while(|path| path.under(folder).is_some());
        below.filter_map(|path| Target::within(folder, path, kind)).collect()
    }

    pub(crate) fn workspace(&self, site: &Site) -> Result<Workspace, Failure> {
        let canonical = Location::from(&site.canonical);
        let manifests =
            self.texts.iter().filter(|(path, _)| path.name(Naming::Whole) == Some(OsStr::new(Reads::MANIFEST)));
        let listed = manifests.filter_map(|(path, text)| match path.under(&canonical) {
            Some(_inside) => Some(Listed::read(self, site, path, text.read())),
            None => Listed::above(path, text.read()).map(Ok),
        });
        Workspace::of(self, site, listed.collect::<Result<Vec<Listed>, Failure>>()?)
    }

    pub(crate) fn path_attribute(attributes: &[Attribute]) -> Option<String> {
        Attributes::from(attributes).text(Tree::PATH_ATTRIBUTE).map(|text| text.to_string())
    }
}
