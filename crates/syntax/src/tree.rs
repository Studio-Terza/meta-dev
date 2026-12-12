use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::io;
use std::sync::Arc;

use file_ports::{Bytes, FileFailure, Location, Naming, Text};
use invariants::Ignoring;
use json_ports::Decode;
use syn::Attribute;
use toml_ports::Toml;
use variant_ports::Enumerated;

use crate::failure::Failure;
use crate::ignored::Ignored;
use crate::model::Attributes;

#[derive(Debug, Default)]
pub struct Holding {
    texts: BTreeMap<Location, Result<Text, io::ErrorKind>>,
    roots: BTreeMap<Location, Result<Location, io::ErrorKind>>,
}

#[derive(Clone, Copy, Debug)]
pub struct Reads;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Beside {
    Manifests,
    Documents,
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

impl Reads {
    pub const MANIFEST: &'static str = "Cargo.toml";
    const BUILD_OUTPUT: &'static str = "target";
    const HIDDEN: u8 = b'.';
    const SOURCE_EXTENSION: &'static str = "rs";

    #[must_use]
    pub fn beside(root: &Location, beside: Beside) -> Vec<Location> {
        match beside {
            Beside::Manifests => root.ancestors().skip(1).map(|directory| directory.join(Reads::MANIFEST)).collect(),
            Beside::Documents => Rooted::VARIANTS.iter().map(|document| root.join(document.as_ref())).collect(),
        }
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
    const PATH_ATTRIBUTE: &'static str = "path";

    pub(crate) fn of(holding: &Holding, working: &Location, given: &Location) -> Result<Tree, Failure> {
        let canonical =
            holding.canonical(&working.join(given)).map_err(|source| Failure::Read { path: given.clone(), source })?;
        let manifests = Reads::beside(&canonical, Beside::Manifests).into_iter();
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
            let beside = directory.parent().map(|parent| parent.join(Reads::MANIFEST));
            let manifest = beside.filter(|manifest| holding.text(manifest).is_some());
            Reads::entered(directory, manifest.as_ref()).is_some()
        };
        Reads::source(path).filter(|source| *source != top && inside.iter().all(entered))
    }

    pub(crate) fn text(&self, path: &Location) -> Option<&str> {
        self.texts.get(path).map(Text::read)
    }

    pub(crate) fn below<'tree>(&'tree self, directory: &'tree Location) -> impl Iterator<Item = &'tree Location> {
        let inside = self.texts.range(directory.clone()..).map(|(path, _)| path);
        inside.take_while(move |path| path.under(directory).is_some())
    }

    pub(crate) fn manifests(&self) -> impl Iterator<Item = &Location> {
        self.texts.keys().filter(|path| path.name(Naming::Whole) == Some(OsStr::new(Reads::MANIFEST)))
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
