use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::iter;
use std::sync::Arc;

use file_ports::{Files, Kind, Location, Naming, Text};
use invariants::Ignoring;
use syn::Attribute;

use crate::failure::Failure;
use crate::ignored::Ignored;
use crate::model::Attributes;

#[derive(Debug, Default)]
struct Level {
    directories: Vec<Location>,
    sources: Vec<Location>,
}

impl Level {
    fn joined(self, other: Level) -> Level {
        Level {
            directories: self.directories.into_iter().chain(other.directories).collect(),
            sources: self.sources.into_iter().chain(other.sources).collect(),
        }
    }
}

#[derive(Debug)]
pub(crate) struct Tree {
    given: Location,
    canonical: Location,
    texts: BTreeMap<Location, Text>,
}

impl Tree {
    const CURRENT: &'static str = ".";
    pub(crate) const MANIFEST: &'static str = "Cargo.toml";
    const BUILD_OUTPUT: &'static str = "target";
    const HIDDEN: u8 = b'.';
    const SOURCE_EXTENSION: &'static str = "rs";
    const PATH_ATTRIBUTE: &'static str = "path";

    pub(crate) fn read(files: &impl Files, working: &Location, given: &Location) -> Result<Tree, Failure> {
        let canonical =
            files.canonical(&working.join(given)).map_err(|source| Failure::Read { path: given.clone(), source })?;
        let above: BTreeMap<Location, Text> = canonical
            .ancestors()
            .skip(1)
            .filter_map(|directory| {
                let manifest = directory.join(Tree::MANIFEST);
                files.read_text(&manifest).ignoring(Ignored::Unlisted).map(|text| (manifest, text))
            })
            .collect();
        let outline = Tree { given: given.clone(), canonical, texts: above };
        let below = Tree::listed(files, &outline.canonical).into_iter().map(|path| match files.read_text(&path) {
            Ok(text) => Ok((path, text)),
            Err(source) => Err(Failure::Read { path: Location::clone(&outline.shown(&path)), source }),
        });
        let read = below.collect::<Result<Vec<(Location, Text)>, Failure>>()?;
        Ok(Tree { texts: outline.texts.into_iter().chain(read).collect(), ..outline })
    }

    fn listed(files: &impl Files, top: &Location) -> Vec<Location> {
        let first = Level { directories: vec![top.clone()], sources: Vec::new() };
        let levels = iter::successors(Some(first), |level| {
            level.directories.first().map(|_entering| {
                let entered = level.directories.iter().map(|directory| Tree::entered(files, directory));
                entered.fold(Level::default(), Level::joined)
            })
        });
        levels.flat_map(|level| level.sources).collect()
    }

    fn entered(files: &impl Files, directory: &Location) -> Level {
        let manifested = files.kind(&directory.join(Tree::MANIFEST));
        let entries = files.entries(directory).ignoring(Ignored::Unlisted).unwrap_or_default();
        let kinded: Vec<(Location, Kind)> =
            entries.into_iter().map(|entry| (entry.clone(), files.kind(&entry))).collect();
        let entering = |entry: &Location| {
            let name = entry.name(Naming::Whole).unwrap_or_default();
            let hidden = name.as_encoded_bytes().first() == Some(&Tree::HIDDEN);
            let built = manifested == Kind::File && name == Tree::BUILD_OUTPUT;
            !hidden && !built
        };
        let source = |entry: &Location| {
            entry.name(Naming::Whole) == Some(OsStr::new(Tree::MANIFEST))
                || entry.name(Naming::Extension) == Some(OsStr::new(Tree::SOURCE_EXTENSION))
        };
        let directories = kinded
            .iter()
            .filter(|(entry, kind)| *kind == Kind::Directory && entering(entry))
            .map(|(entry, _)| entry.clone());
        let sources =
            kinded.iter().filter(|(entry, kind)| *kind == Kind::File && source(entry)).map(|(entry, _)| entry.clone());
        Level { directories: directories.collect(), sources: sources.collect() }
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
