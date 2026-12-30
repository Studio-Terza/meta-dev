use std::collections::BTreeMap;

use file_ports::{FileFailure, Files, Kind, Location, Text};
use invariants::Ignoring;
use pipeline::{Stepping, Walk};
use syntax::{Reads, Rooted};
use variant_ports::Enumerated;

use crate::Gathered;
use crate::ignored::Ignored;

#[derive(Debug, Default)]
struct Level {
    directories: Vec<Location>,
    sources: Vec<Location>,
}

#[derive(Debug)]
pub struct Gathering<'files, Held> {
    gathered: Gathered,
    files: &'files Held,
}

impl<Held: Files> Gathering<'_, Held> {
    pub fn read(files: &Held, working: &Location, roots: &[Location]) -> Gathered {
        let given = roots.iter().map(|root| working.join(root.clone()));
        Walk::stepped(Gathering { gathered: Gathered::default(), files }, given).gathered
    }

    pub fn named(files: &Held, paths: &[Location]) -> BTreeMap<Location, Result<Text, FileFailure>> {
        paths.iter().map(|path| (path.clone(), files.read_text(path))).collect()
    }

    fn listed(files: &Held, top: &Location) -> Vec<Location> {
        let first = Level { directories: vec![top.clone()], sources: Vec::new() };
        let levels = std::iter::successors(Some(first), |level| {
            level.directories.first().map(|_entering| {
                let entered = level.directories.iter().map(|directory| Gathering::entered(files, directory));
                entered.reduce(Level::joined).unwrap_or_default()
            })
        });
        levels.flat_map(|level| level.sources).collect()
    }

    fn entered(files: &Held, directory: &Location) -> Level {
        let beside = directory.join(Reads::MANIFEST);
        let manifest = Some(&beside).filter(|manifest| files.kind(manifest) == Kind::File);
        let entries = files.entries(directory).ignoring(Ignored::Unlisted).unwrap_or_default();
        let kinded: Vec<Entry> =
            entries.into_iter().map(|entry| Entry { kind: files.kind(&entry), path: entry }).collect();
        let directories = kinded
            .iter()
            .filter(|entry| entry.kind == Kind::Directory)
            .filter_map(|entry| Reads::entered(&entry.path, manifest).cloned());
        let sources =
            kinded.iter().filter(|entry| entry.kind == Kind::File).filter_map(|entry| Reads::source(&entry.path));
        Level { directories: directories.collect(), sources: sources.cloned().collect() }
    }
}

#[derive(Debug)]
struct Entry {
    path: Location,
    kind: Kind,
}

impl Level {
    fn joined(self, other: Level) -> Level {
        Level {
            directories: self.directories.into_iter().chain(other.directories).collect(),
            sources: self.sources.into_iter().chain(other.sources).collect(),
        }
    }
}

impl<'files, Held: Files> Stepping for Gathering<'files, Held> {
    type Item = Location;

    fn stepped(self, joined: Location) -> Gathering<'files, Held> {
        let Gathering { gathered, files } = self;
        let found = files.canonical(&joined);
        let walked: Vec<Location> = match found.as_ref() {
            Ok(canonical) => {
                let documents = Rooted::VARIANTS.iter().map(|document| canonical.join(document.to_string()));
                let below = Gathering::listed(files, canonical).into_iter().chain(documents);
                Reads::above(canonical).into_iter().chain(below).collect()
            }
            Err(_unfound) => Vec::new(),
        };
        let Gathered { holding, queries } = gathered.added(Gathering::named(files, &walked));
        Gathering { gathered: Gathered { holding: holding.rooted(&joined, found), queries }, files }
    }
}
