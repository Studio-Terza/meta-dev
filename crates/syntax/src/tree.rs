use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::io;
use std::iter;
use std::sync::Arc;

use file_ports::{Bytes, FileFailure, Files, Kind, Location, Naming, Text};
use invariants::Ignoring;
use json_ports::Decode;
use pipeline::{Stepping, Walk};
use syn::Attribute;
use toml_ports::Toml;
use variant_ports::Enumerated;

use crate::failure::Failure;
use crate::ignored::Ignored;
use crate::model::Attributes;

#[derive(Debug, Default)]
struct Level {
    directories: Vec<Location>,
    sources: Vec<Location>,
}

#[derive(Debug, Default)]
pub struct Holding {
    texts: BTreeMap<Location, Result<Text, io::ErrorKind>>,
    roots: BTreeMap<Location, Result<Location, io::ErrorKind>>,
}

#[derive(Debug)]
struct Reading<'files, Held> {
    holding: Holding,
    files: &'files Held,
}

impl<'files, Held: Files> Stepping for Reading<'files, Held> {
    type Item = Location;

    fn stepped(self, joined: Location) -> Reading<'files, Held> {
        let Reading { holding, files } = self;
        let found = files.canonical(&joined).map_err(|failure| io::Error::from(failure).kind());
        let walked: Vec<Location> = match &found {
            Ok(canonical) => {
                let above = canonical.ancestors().skip(1).map(|directory| directory.join(Tree::MANIFEST));
                let rooted = Rooted::VARIANTS.iter().map(|document| canonical.join(document.as_ref()));
                let below = Tree::listed(files, canonical).into_iter().chain(rooted);
                above.chain(below).collect()
            }
            Err(_unfound) => Vec::new(),
        };
        let Holding { texts, roots: placed } = holding.added(files, &walked);
        let roots = placed.into_iter().chain([(joined.normalized(), found)]).collect();
        Reading { holding: Holding { texts, roots }, files }
    }
}

#[derive(strum::AsRefStr, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rooted {
    #[strum(serialize = "smells.toml")]
    Smells,
    #[strum(serialize = "audit.toml")]
    Audit,
}

#[derive(Debug)]
pub(crate) struct Tree {
    given: Location,
    canonical: Location,
    texts: BTreeMap<Location, Text>,
}

impl Level {
    fn joined(self, other: Level) -> Level {
        Level {
            directories: self.directories.into_iter().chain(other.directories).collect(),
            sources: self.sources.into_iter().chain(other.sources).collect(),
        }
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
    pub fn read(files: &impl Files, working: &Location, roots: &[Location]) -> Holding {
        let given = roots.iter().map(|root| working.join(root));
        Walk::stepped(Reading { holding: Holding::default(), files }, given).holding
    }

    #[must_use]
    pub fn added(self, files: &impl Files, paths: &[Location]) -> Holding {
        let texts = paths.iter().filter_map(|path| match files.read_text(path) {
            Ok(text) => Some((path.normalized(), Ok(text))),
            Err(FileFailure::Missing(_absent)) => None,
            Err(FileFailure::Failed(failure)) => Some((path.normalized(), Err(failure.kind()))),
        });
        Holding { texts: self.texts.into_iter().chain(texts).collect(), ..self }
    }

    #[must_use]
    pub fn text(&self, path: &Location) -> Option<&Text> {
        self.held(path).and_then(|held| held.ignoring(Ignored::Unread))
    }

    fn held(&self, path: &Location) -> Option<Result<&Text, FileFailure>> {
        let held = self.texts.get(&path.normalized())?;
        Some(held.as_ref().map_err(|kind| FileFailure::Failed(io::Error::from(*kind))))
    }

    pub fn below<'held>(&'held self, directory: &'held Location) -> impl Iterator<Item = &'held Location> {
        let inside = self.texts.range(directory.clone()..).map(|(path, _)| path);
        inside.take_while(move |path| path.under(directory).is_some())
    }

    fn canonical(&self, joined: &Location) -> Result<Location, FileFailure> {
        let normalized = joined.normalized();
        let held = || self.below(&normalized).next().map(|_present| normalized.clone()).ok_or(io::ErrorKind::NotFound);
        let found = self.roots.get(&normalized).cloned().unwrap_or_else(held);
        found.map_err(|kind| FileFailure::from(io::Error::from(kind)))
    }
}

impl Tree {
    const CURRENT: &'static str = ".";
    pub(crate) const MANIFEST: &'static str = "Cargo.toml";
    const BUILD_OUTPUT: &'static str = "target";
    const HIDDEN: u8 = b'.';
    const SOURCE_EXTENSION: &'static str = "rs";
    const PATH_ATTRIBUTE: &'static str = "path";

    pub(crate) fn of(holding: &Holding, working: &Location, given: &Location) -> Result<Tree, Failure> {
        let canonical =
            holding.canonical(&working.join(given)).map_err(|source| Failure::Read { path: given.clone(), source })?;
        let manifests = canonical.ancestors().skip(1).map(|directory| directory.join(Tree::MANIFEST));
        let above = manifests.filter_map(|path| holding.text(&path).map(|text| (path, text.clone())));
        let outline = Tree { given: given.clone(), canonical: canonical.clone(), texts: above.collect() };
        let below = holding.below(&canonical).filter_map(|path| Tree::kept(holding, &canonical, path));
        let reads =
            below.filter_map(|path| holding.held(path).map(|held| (path, held))).map(|(path, held)| match held {
                Ok(text) => Ok((path.clone(), text.clone())),
                Err(source) => Err(Failure::Read { path: Location::clone(&outline.shown(path)), source }),
            });
        let read = reads.collect::<Result<Vec<(Location, Text)>, Failure>>()?;
        Ok(Tree { texts: outline.texts.into_iter().chain(read).collect(), ..outline })
    }

    fn kept<'path>(holding: &Holding, top: &Location, path: &'path Location) -> Option<&'path Location> {
        let directories = path.ancestors().skip(1).take_while(|directory| directory.under(top).is_some());
        let inside: Vec<Location> = directories.filter(|directory| directory != top).collect();
        let entered = |directory: &Location| {
            let manifested =
                directory.parent().is_some_and(|parent| holding.text(&parent.join(Tree::MANIFEST)).is_some());
            Tree::entering(directory, manifested).is_some()
        };
        Tree::source(path).filter(|source| *source != top && inside.iter().all(entered))
    }

    fn entering(directory: &Location, manifested: bool) -> Option<&Location> {
        let name = directory.name(Naming::Whole).unwrap_or_default();
        let hidden = name.as_encoded_bytes().first() == Some(&Tree::HIDDEN);
        let built = manifested && name == Tree::BUILD_OUTPUT;
        (!hidden && !built).then_some(directory)
    }

    fn source(path: &Location) -> Option<&Location> {
        let named = path.name(Naming::Whole) == Some(OsStr::new(Tree::MANIFEST))
            || path.name(Naming::Extension) == Some(OsStr::new(Tree::SOURCE_EXTENSION));
        named.then_some(path)
    }

    fn listed(files: &impl Files, top: &Location) -> Vec<Location> {
        let first = Level { directories: vec![top.clone()], sources: Vec::new() };
        let levels = iter::successors(Some(first), |level| {
            level.directories.first().map(|_entering| {
                let entered = level.directories.iter().map(|directory| Tree::entered(files, directory));
                entered.reduce(Level::joined).unwrap_or_default()
            })
        });
        levels.flat_map(|level| level.sources).collect()
    }

    fn entered(files: &impl Files, directory: &Location) -> Level {
        let manifested = files.kind(&directory.join(Tree::MANIFEST)) == Kind::File;
        let entries = files.entries(directory).ignoring(Ignored::Unlisted).unwrap_or_default();
        let kinded: Vec<(Location, Kind)> =
            entries.into_iter().map(|entry| (entry.clone(), files.kind(&entry))).collect();
        let directories = kinded
            .iter()
            .filter(|(_entry, kind)| *kind == Kind::Directory)
            .filter_map(|(entry, _)| Tree::entering(entry, manifested).cloned());
        let sources =
            kinded.iter().filter(|(_entry, kind)| *kind == Kind::File).filter_map(|(entry, _)| Tree::source(entry));
        Level { directories: directories.collect(), sources: sources.cloned().collect() }
    }

    pub(crate) fn text(&self, path: &Location) -> Option<&str> {
        self.texts.get(path).map(Text::read)
    }

    pub(crate) fn below<'tree>(&'tree self, directory: &'tree Location) -> impl Iterator<Item = &'tree Location> {
        let inside = self.texts.range(directory.clone()..).map(|(path, _)| path);
        inside.take_while(move |path| path.under(directory).is_some())
    }

    pub(crate) fn manifests(&self) -> impl Iterator<Item = &Location> {
        self.texts.keys().filter(|path| path.name(Naming::Whole) == Some(OsStr::new(Tree::MANIFEST)))
    }

    pub(crate) fn root(&self) -> &Location {
        &self.canonical
    }

    pub(crate) fn rooted<Document: Decode + Default>(
        &self,
        holding: &Holding,
        rooted: Rooted,
    ) -> Result<Document, Failure> {
        let path = self.canonical.join(rooted.as_ref());
        let parsed = holding.text(&path).map(|read| Toml::read(read.read()));
        parsed
            .unwrap_or_else(|| Ok(Document::default()))
            .map_err(|source| Failure::Manifest { path: Location::clone(&self.shown(&path)), source })
    }

    pub(crate) fn shown(&self, real: &Location) -> Arc<Location> {
        let inside = real.strip_prefix(&self.canonical).ignoring(Ignored::Outside);
        let shown = inside.map_or_else(
            || real.clone(),
            |relative| {
                if self.given == Location::from(Tree::CURRENT) { relative } else { self.given.join(&relative) }
            },
        );
        Arc::new(shown)
    }

    pub(crate) fn empty(&self) -> Failure {
        Failure::NoSources { path: self.given.clone() }
    }

    pub(crate) fn path_attribute(attributes: &[Attribute]) -> Option<String> {
        Attributes::from(attributes).text(Tree::PATH_ATTRIBUTE).map(|text| text.value)
    }
}
