use std::collections::BTreeMap;
use std::sync::Arc;
use std::{io, iter};

use file_ports::{Bytes, FileFailure, Location, Naming, Part, Text};
use invariants::Ignoring;
use json_ports::Decode;
use toml_ports::Toml;

use crate::failure::Unfound;
use crate::ignored::Ignored;

#[derive(strum::Display, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Filed {
    #[strum(to_string = "Cargo.toml")]
    Manifest,
    #[strum(to_string = "main.rs")]
    Main,
    #[strum(to_string = "mod.rs")]
    Module,
    #[strum(to_string = "rs")]
    Rust,
    #[strum(to_string = "src")]
    Sources,
    #[strum(to_string = "CACHEDIR.TAG")]
    Cached,
    #[strum(to_string = "HEAD")]
    Head,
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

#[derive(strum::Display, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Rooted {
    #[strum(to_string = "smells.toml")]
    Smells,
    #[strum(to_string = "audit.toml")]
    Audit,
}

#[derive(Debug)]
pub struct Tree {
    given: Location,
    canonical: Location,
    texts: BTreeMap<Location, Text>,
}

#[derive(Debug)]
pub struct Spotted {
    pub real: Location,
    pub shown: Arc<Location>,
}

impl From<Filed> for Location {
    fn from(filed: Filed) -> Location {
        Location::from(&Text::told(&filed))
    }
}

impl From<Rooted> for Location {
    fn from(rooted: Rooted) -> Location {
        Location::from(&Text::told(&rooted))
    }
}

impl Reads {
    #[must_use]
    pub fn above(root: &Location) -> Vec<Location> {
        let above = iter::successors(root.parent(), Location::parent);
        above.map(|directory| directory.join(Filed::Manifest)).collect()
    }

    #[must_use]
    pub fn entered(entries: &[Location]) -> Reading {
        let tags = [Filed::Cached, Filed::Head].map(|tag| Some(Location::from(tag)));
        if entries.iter().any(|entry| tags.contains(&entry.name(Naming::Whole))) {
            Reading::Passed
        } else {
            Reading::Read
        }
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
            let undecoded = |_untexted| FileFailure::from(io::ErrorKind::InvalidData);
            (path.normalized(), Text::try_from(&bytes).map_err(undecoded))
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
        let absent = || FileFailure::from(io::ErrorKind::NotFound);
        let held = || self.below(&normalized).next().map(|_present| normalized.clone()).ok_or_else(absent);
        self.roots.get(&normalized).cloned().unwrap_or_else(held)
    }
}

impl Tree {
    pub fn of(holding: &Holding, working: &Location, given: &Location) -> Result<Tree, Unfound> {
        let canonical =
            holding.canonical(&working.join(given)).map_err(|source| Unfound::Read { path: given.clone(), source })?;
        let manifests = Reads::above(&canonical).into_iter();
        let above = manifests.filter_map(|path| holding.text(&path).map(|text| (path, text.clone())));
        let outline = Tree { given: given.clone(), canonical: canonical.clone(), texts: above.collect() };
        let kept = holding.below(&canonical).filter(|path| Reads::file(path) == Reading::Read);
        let reads =
            kept.filter_map(|path| holding.held(path).map(|held| (path, held))).map(|(path, held)| match held {
                Ok(text) => Ok((path.clone(), text.clone())),
                Err(source) => Err(Unfound::Read { path: Location::clone(&outline.shown(path)), source }),
            });
        let read = reads.collect::<Result<Vec<(Location, Text)>, Unfound>>()?;
        Ok(Tree { texts: outline.texts.into_iter().chain(read).collect(), ..outline })
    }

    #[must_use]
    pub fn text(&self, path: &Location) -> Option<&Text> {
        self.texts.get(path)
    }

    pub fn below<'tree>(&'tree self, directory: &'tree Location) -> impl Iterator<Item = &'tree Location> {
        let inside = self.texts.range(directory.clone()..).map(|(path, _)| path);
        inside.take_while(move |path| path.strip_prefix(directory).is_ok())
    }

    pub fn sources(&self) -> impl Iterator<Item = &Location> {
        let rust = Some(Location::from(Filed::Rust));
        self.below(&self.canonical).filter(move |path| path.name(Naming::Extension) == rust)
    }

    pub(crate) fn manifests(&self) -> Manifests<'_> {
        let paths = self.texts.keys();
        let named = paths.filter(|path| path.name(Naming::Whole) == Some(Location::from(Filed::Manifest)));
        let (inside, above) = named.partition(|path| path.strip_prefix(&self.canonical).is_ok());
        Manifests { inside, above }
    }

    #[must_use]
    pub fn spotted(&self, place: &Location) -> Spotted {
        let real = self.canonical.join(place);
        Spotted { shown: self.shown(&real), real }
    }

    pub fn rooted<Document: Decode + Default>(&self, holding: &Holding, rooted: Rooted) -> Result<Document, Unfound> {
        let path = self.canonical.join(rooted);
        let parsed = holding.text(&path).map(Toml::read);
        parsed
            .unwrap_or_else(|| Ok(Document::default()))
            .map_err(|source| Unfound::Manifest { path: Location::clone(&self.shown(&path)), source })
    }

    #[must_use]
    pub fn shown(&self, real: &Location) -> Arc<Location> {
        let inside = real.strip_prefix(&self.canonical).ignoring(Ignored::Outside);
        let current = Location::from(Part::Current);
        let shown = inside.map_or_else(
            || real.clone(),
            |relative| if self.given == current { relative } else { self.given.join(&relative) },
        );
        Arc::new(shown)
    }

    pub(crate) fn empty(&self) -> Unfound {
        Unfound::NoSources { path: self.given.clone() }
    }
}
