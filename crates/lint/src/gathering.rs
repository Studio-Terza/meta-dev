use std::collections::BTreeMap;

use file_ports::{FileFailure, Files, Kind, Location, Text};
use pipeline::{Stepping, Walk};
use syntax::{Holding, Reads, Rooted};
use variant_ports::Enumerated;

#[derive(Debug, Default)]
struct Level {
    directories: Vec<Location>,
    sources: Vec<Location>,
    unlisted: Vec<Unlisted>,
}

#[derive(Debug)]
struct Unlisted {
    directory: Location,
    failure: FileFailure,
}

#[derive(Debug)]
pub struct Gathering<'files, Held> {
    holding: Holding,
    files: &'files Held,
}

impl<Held: Files> Gathering<'_, Held> {
    pub fn read(files: &Held, working: &Location, roots: &[Location]) -> Holding {
        let given = roots.iter().map(|root| working.join(root));
        Walk::stepped(Gathering { holding: Holding::default(), files }, given).holding
    }

    pub fn named(files: &Held, paths: &[Location]) -> BTreeMap<Location, Result<Text, FileFailure>> {
        paths.iter().map(|path| (path.clone(), files.read_text(path))).collect()
    }

    fn listed(files: &Held, top: &Location) -> Level {
        let first = Level { directories: vec![top.clone()], ..Level::default() };
        let levels = std::iter::successors(Some(first), |level| {
            level.directories.first().map(|_entering| {
                let entered = level.directories.iter().map(|directory| Gathering::entered(files, directory));
                entered.reduce(Level::joined).unwrap_or_default()
            })
        });
        levels.reduce(Level::joined).unwrap_or_default()
    }

    fn entered(files: &Held, directory: &Location) -> Level {
        let beside = directory.join(Reads::MANIFEST);
        let manifest = Some(&beside).filter(|manifest| files.kind(manifest).only(Kind::File).is_some());
        let entries = match files.entries(directory) {
            Ok(entries) => entries,
            Err(failure) => {
                let unlisted = vec![Unlisted { directory: directory.clone(), failure }];
                return Level { unlisted, ..Level::default() };
            }
        };
        let kinded: Vec<Entry> =
            entries.into_iter().map(|entry| Entry { kind: files.kind(&entry), path: entry }).collect();
        let directories = kinded
            .iter()
            .filter_map(|entry| entry.kind.only(Kind::Directory).and(Reads::entered(&entry.path, manifest)))
            .cloned();
        let sources = kinded.iter().filter_map(|entry| entry.kind.only(Kind::File).and(Reads::source(&entry.path)));
        Level { directories: directories.collect(), sources: sources.cloned().collect(), unlisted: Vec::new() }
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
            unlisted: self.unlisted.into_iter().chain(other.unlisted).collect(),
        }
    }
}

impl<'files, Held: Files> Stepping for Gathering<'files, Held> {
    type Item = Location;

    fn stepped(self, joined: Location) -> Gathering<'files, Held> {
        let Gathering { holding, files } = self;
        let found = files.canonical(&joined);
        let level = match found.as_ref() {
            Ok(canonical) => {
                let Level { sources, unlisted, .. } = Gathering::listed(files, canonical);
                let documents = Rooted::VARIANTS.iter().map(|document| canonical.join(document.as_ref()));
                let below = sources.into_iter().chain(documents);
                let walked = Reads::above(canonical).into_iter().chain(below).collect();
                Level { directories: Vec::new(), sources: walked, unlisted }
            }
            Err(_unfound) => Level::default(),
        };
        let refused = level.unlisted.into_iter().map(|held| (held.directory, Err(held.failure)));
        let read = Gathering::named(files, &level.sources).into_iter().chain(refused).collect();
        Gathering { holding: holding.added(read).rooted(&joined, found), files }
    }
}
