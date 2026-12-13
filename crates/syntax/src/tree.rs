use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::io;
use std::sync::Arc;

use file_ports::{Bytes, FileFailure, Location, Naming, Text};
use json_ports::Decode;
use syn::Attribute;
use toml_ports::Toml;

use crate::failure::Failure;
use crate::model::Attributes;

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
    given: Location,
    under: Location,
    canonical: Location,
    texts: BTreeMap<Location, Text>,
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

    pub fn text(&self, path: &Location) -> Result<Option<&Text>, FileFailure> {
        self.held(path).transpose()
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
    const PATH_ATTRIBUTE: &'static str = "path";

    pub(crate) fn of(holding: &Holding, working: &Location, given: &Location) -> Result<Tree, Failure> {
        let canonical =
            holding.canonical(&working.join(given)).map_err(|source| Failure::Read { path: given.clone(), source })?;
        let under = given.normalized();
        let outline = Tree { given: given.clone(), under, canonical: canonical.clone(), texts: BTreeMap::new() };
        let inside = holding.below(&canonical).map(|path| outline.read(holding, path).map(|text| (path, text)));
        let held = inside.collect::<Result<Vec<(&Location, Option<Text>)>, Failure>>()?;
        let read_above = Reads::above(&canonical)
            .into_iter()
            .map(|path| outline.read(holding, &path).map(|text| text.map(|read| (path, read))));
        let above = read_above.collect::<Result<Vec<Option<(Location, Text)>>, Failure>>()?;
        let keeping = held.into_iter().map(|(path, text)| outline.keeping(holding, path).map(|kept| kept.zip(text)));
        let below = keeping.collect::<Result<Vec<Option<(&Location, Text)>>, Failure>>()?;
        let read = below.into_iter().flatten().map(|(path, text)| (path.clone(), text));
        let texts = above.into_iter().flatten().chain(read).collect();
        Ok(Tree { texts, ..outline })
    }

    fn read(&self, holding: &Holding, path: &Location) -> Result<Option<Text>, Failure> {
        let held =
            holding.text(path).map_err(|source| Failure::Read { path: Location::clone(&self.shown(path)), source })?;
        Ok(held.cloned())
    }

    fn keeping<'path>(&self, holding: &Holding, path: &'path Location) -> Result<Option<&'path Location>, Failure> {
        let top = &self.canonical;
        let directories = path.ancestors().skip(1).take_while(|directory| directory.under(top).is_some());
        let inside: Vec<Location> = directories.filter(|directory| directory != top).collect();
        let entering = inside.iter().map(|directory| self.opened(holding, directory));
        let entered = entering.collect::<Result<Vec<Option<Location>>, Failure>>()?;
        let every = entered.iter().all(Option::is_some);
        Ok(Reads::source(path).filter(|source| *source != top && every))
    }

    fn opened(&self, holding: &Holding, directory: &Location) -> Result<Option<Location>, Failure> {
        let beside = directory.parent().map(|parent| parent.join(Reads::MANIFEST));
        let read = beside.as_ref().map(|path| self.read(holding, path)).transpose()?;
        let manifest = read.flatten().and(beside);
        Ok(Reads::entered(directory, manifest.as_ref()).cloned())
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
        let parsed = self.read(holding, &path)?.map(|read| Toml::read(read.read()));
        parsed
            .unwrap_or_else(|| Ok(Document::default()))
            .map_err(|source| Failure::Manifest { path: Location::clone(&self.shown(&path)), source })
    }

    pub(crate) fn shown(&self, real: &Location) -> Arc<Location> {
        let shown = match real.inside(&self.canonical) {
            None => real.clone(),
            Some(relative) => self.under.components().chain(relative.components()).collect(),
        };
        Arc::new(shown)
    }

    pub(crate) fn empty(&self) -> Failure {
        Failure::NoSources { path: self.given.clone() }
    }

    pub(crate) fn path_attribute(attributes: &[Attribute]) -> Option<String> {
        Attributes::from(attributes).text(Tree::PATH_ATTRIBUTE).map(|text| text.value)
    }
}
