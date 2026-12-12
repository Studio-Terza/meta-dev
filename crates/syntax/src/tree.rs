use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::sync::Arc;

use file_ports::{Bytes, Location, Naming, Text};
use invariants::Ignoring;
use json_ports::Decode;
use machine::Refusal;
use syn::Attribute;
use toml_ports::Toml;

use crate::failure::Failure;
use crate::ignored::Ignored;
use crate::model::Attributes;

#[derive(Debug, Default)]
pub struct Holding {
    texts: BTreeMap<Location, Result<Text, Refusal>>,
    roots: BTreeMap<Location, Result<Location, Refusal>>,
}

#[derive(strum::AsRefStr, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rooted {
    #[strum(serialize = "smells.toml")]
    Smells,
    #[strum(serialize = "audit.toml")]
    Audit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Parent {
    Package,
    Plain,
}

#[derive(Debug)]
pub(crate) struct Tree {
    given: Location,
    canonical: Location,
    texts: BTreeMap<Location, Text>,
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
            let text = String::from_utf8(bytes.read().to_vec()).map(Text::new).map_err(Refusal::said);
            (path.normalized(), text)
        });
        Holding { texts: decoded.collect(), ..Holding::default() }
    }
}

impl Holding {
    pub(crate) fn found(
        texts: BTreeMap<Location, Result<Text, Refusal>>,
        roots: BTreeMap<Location, Result<Location, Refusal>>,
    ) -> Holding {
        Holding { texts, roots }
    }

    #[must_use]
    pub fn text(&self, path: &Location) -> Option<&Text> {
        self.held(path).and_then(|held| held.ignoring(Ignored::Unread))
    }

    fn held(&self, path: &Location) -> Option<Result<&Text, Refusal>> {
        let held = self.texts.get(&path.normalized())?;
        Some(held.as_ref().map_err(Refusal::clone))
    }

    pub fn below<'held>(&'held self, directory: &'held Location) -> impl Iterator<Item = &'held Location> {
        let inside = self.texts.range(directory.clone()..).map(|(path, _)| path);
        inside.take_while(move |path| path.under(directory).is_some())
    }

    fn canonical(&self, joined: &Location) -> Result<Location, Refusal> {
        let normalized = joined.normalized();
        let held = || self.below(&normalized).next().map(|_present| normalized.clone()).ok_or(Refusal::Missing);
        self.roots.get(&normalized).cloned().unwrap_or_else(held)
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
            let manifested = directory.parent().filter(|parent| holding.text(&parent.join(Tree::MANIFEST)).is_some());
            let parent = manifested.map_or(Parent::Plain, |_package| Parent::Package);
            Tree::entering(directory, parent).is_some()
        };
        Tree::source(path).filter(|source| *source != top && inside.iter().all(entered))
    }

    pub(crate) fn entering(directory: &Location, parent: Parent) -> Option<&Location> {
        let name = directory.name(Naming::Whole).unwrap_or_default();
        let hidden = name.as_encoded_bytes().first() == Some(&Tree::HIDDEN);
        let built = parent == Parent::Package && name == Tree::BUILD_OUTPUT;
        (!hidden && !built).then_some(directory)
    }

    pub(crate) fn source(path: &Location) -> Option<&Location> {
        let named = path.name(Naming::Whole) == Some(OsStr::new(Tree::MANIFEST))
            || path.name(Naming::Extension) == Some(OsStr::new(Tree::SOURCE_EXTENSION));
        named.then_some(path)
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
