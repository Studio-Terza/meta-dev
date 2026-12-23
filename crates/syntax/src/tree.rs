use std::collections::BTreeMap;
use std::io;
use std::sync::Arc;

use file_ports::{Bytes, FileFailure, Location, Naming, Text};
use invariants::Ignoring;
use json_ports::Decode;
use toml_ports::Toml;

use crate::failure::Failure;
use crate::ignored::Ignored;

#[derive(strum::IntoStaticStr, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filed {
    #[strum(serialize = "Cargo.toml")]
    Manifest,
    #[strum(serialize = "main.rs")]
    Main,
    #[strum(serialize = "mod.rs")]
    Module,
    #[strum(serialize = "rs")]
    Rust,
    #[strum(serialize = "src")]
    Sources,
    #[strum(serialize = "target")]
    Built,
}

#[derive(Debug, Default)]
pub struct Holding {
    texts: BTreeMap<Location, Result<Text, FileFailure>>,
    roots: BTreeMap<Location, Result<Location, FileFailure>>,
}

#[derive(Clone, Copy, Debug)]
pub struct Reads;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reading {
    Read,
    Passed,
}

#[derive(Debug)]
pub(crate) struct Manifests<'tree> {
    pub inside: Vec<&'tree Location>,
    pub above: Vec<&'tree Location>,
}

#[derive(strum::IntoStaticStr, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rooted {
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

#[derive(Debug)]
pub(crate) struct Spotted {
    pub real: Location,
    pub shown: Arc<Location>,
}

impl From<Filed> for Location {
    fn from(filed: Filed) -> Location {
        Location::from(<&str>::from(filed))
    }
}

impl From<Rooted> for Location {
    fn from(rooted: Rooted) -> Location {
        Location::from(<&str>::from(rooted))
    }
}

impl Reads {
    #[must_use]
    pub fn above(root: &Location) -> Vec<Location> {
        root.ancestors().skip(1).map(|directory| directory.join(Filed::Manifest)).collect()
    }

    #[must_use]
    pub fn directory(path: &Location, manifest: Option<&Location>) -> Reading {
        let name = path.name(Naming::Whole).unwrap_or_default();
        let hidden = matches!(name.to_string().chars().next(), Some('.'));
        let built = manifest.is_some() && name == Location::from(Filed::Built);
        if hidden || built { Reading::Passed } else { Reading::Read }
    }

    #[must_use]
    pub fn file(path: &Location) -> Reading {
        let named = path.name(Naming::Whole) == Some(Location::from(Filed::Manifest))
            || path.name(Naming::Extension) == Some(Location::from(Filed::Rust));
        if named { Reading::Read } else { Reading::Passed }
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
            let text = Text::try_from(&bytes);
            let undecoded = |_untexted| FileFailure::from(io::Error::from(io::ErrorKind::InvalidData));
            (path.normalized(), text.map_err(undecoded))
        });
        Holding { texts: decoded.collect(), ..Holding::default() }
    }
}

impl Holding {
    #[must_use]
    pub fn added(self, read: BTreeMap<Location, Result<Text, FileFailure>>) -> Holding {
        let texts = read.into_iter().filter_map(|(path, held)| match held {
            Err(FileFailure::Missing(_absent)) => None,
            Ok(_) | Err(FileFailure::Failed(_)) => Some((path.normalized(), held)),
        });
        Holding { texts: self.texts.into_iter().chain(texts).collect(), ..self }
    }

    #[must_use]
    pub fn rooted(self, given: &Location, canonical: Result<Location, FileFailure>) -> Holding {
        let roots = self.roots.into_iter().chain([(given.normalized(), canonical)]).collect();
        Holding { roots, ..self }
    }

    #[must_use]
    pub fn text(&self, path: &Location) -> Option<&Text> {
        self.held(path).and_then(|held| held.ignoring(Ignored::Unread))
    }

    fn held(&self, path: &Location) -> Option<Result<&Text, FileFailure>> {
        self.texts.get(&path.normalized()).map(|held| held.as_ref().map_err(FileFailure::clone))
    }

    pub fn below<'held>(&'held self, directory: &'held Location) -> impl Iterator<Item = &'held Location> {
        let inside = self.texts.range(directory.clone()..).map(|(path, _)| path);
        inside.take_while(move |path| path.strip_prefix(directory).is_ok())
    }

    fn canonical(&self, joined: &Location) -> Result<Location, FileFailure> {
        let normalized = joined.normalized();
        let absent = || FileFailure::from(io::Error::from(io::ErrorKind::NotFound));
        let held = || self.below(&normalized).next().map(|_present| normalized.clone()).ok_or_else(absent);
        self.roots.get(&normalized).cloned().unwrap_or_else(held)
    }
}

impl Tree {
    pub(crate) fn of(holding: &Holding, working: &Location, given: &Location) -> Result<Tree, Failure> {
        let canonical =
            holding.canonical(&working.join(given)).map_err(|source| Failure::Read { path: given.clone(), source })?;
        let manifests = Reads::above(&canonical).into_iter();
        let above = manifests.filter_map(|path| holding.text(&path).map(|text| (path, text.clone())));
        let outline = Tree { given: given.clone(), canonical: canonical.clone(), texts: above.collect() };
        let kept = Tree::kept(holding, &canonical);
        let reads =
            kept.filter_map(|path| holding.held(path).map(|held| (path, held))).map(|(path, held)| match held {
                Ok(text) => Ok((path.clone(), text.clone())),
                Err(source) => Err(Failure::Read { path: Location::clone(&outline.shown(path)), source }),
            });
        let read = reads.collect::<Result<Vec<(Location, Text)>, Failure>>()?;
        Ok(Tree { texts: outline.texts.into_iter().chain(read).collect(), ..outline })
    }

    fn kept<'held>(holding: &'held Holding, top: &'held Location) -> impl Iterator<Item = &'held Location> {
        let entered = |directory: &Location| {
            let beside = directory.parent().map(|parent| parent.join(Filed::Manifest));
            let manifest = beside.filter(|manifest| holding.text(manifest).is_some());
            Reads::directory(directory, manifest.as_ref()) == Reading::Read
        };
        holding.below(top).filter(move |path| {
            let inside = path.ancestors().skip(1).take_while(|directory| directory != top);
            *path != top && Reads::file(path) == Reading::Read && inside.collect::<Vec<Location>>().iter().all(entered)
        })
    }

    pub(crate) fn text(&self, path: &Location) -> Option<&Text> {
        self.texts.get(path)
    }

    pub(crate) fn below<'tree>(&'tree self, directory: &'tree Location) -> impl Iterator<Item = &'tree Location> {
        let inside = self.texts.range(directory.clone()..).map(|(path, _)| path);
        inside.take_while(move |path| path.strip_prefix(directory).is_ok())
    }

    pub(crate) fn manifests(&self) -> Manifests<'_> {
        let paths = self.texts.keys();
        let named = paths.filter(|path| path.name(Naming::Whole) == Some(Location::from(Filed::Manifest)));
        let (inside, above) = named.partition(|path| path.strip_prefix(&self.canonical).is_ok());
        Manifests { inside, above }
    }

    pub(crate) fn spotted(&self, place: &Location) -> Spotted {
        let real = self.canonical.join(place);
        Spotted { shown: self.shown(&real), real }
    }

    pub(crate) fn rooted<Document: Decode + Default>(
        &self,
        holding: &Holding,
        rooted: Rooted,
    ) -> Result<Document, Failure> {
        let path = self.canonical.join(rooted);
        let parsed = holding.text(&path).map(Toml::read);
        parsed
            .unwrap_or_else(|| Ok(Document::default()))
            .map_err(|source| Failure::Manifest { path: Location::clone(&self.shown(&path)), source })
    }

    pub(crate) fn shown(&self, real: &Location) -> Arc<Location> {
        let inside = real.strip_prefix(&self.canonical).ignoring(Ignored::Outside);
        let shown = inside.map_or_else(
            || real.clone(),
            |relative| if self.given == Location::from(".") { relative } else { self.given.join(&relative) },
        );
        Arc::new(shown)
    }

    pub(crate) fn empty(&self) -> Failure {
        Failure::NoSources { path: self.given.clone() }
    }
}
