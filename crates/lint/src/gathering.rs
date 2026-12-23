use std::collections::BTreeMap;
use std::iter;

use file_ports::{FileFailure, Files, Kind, Location, Text};
use invariants::Ignoring;
use pipeline::{Measure, Stepping, Walk};
use variant_ports::Enumerated;
use workspace::{Holding, Reading, Reads, Rooted};

use crate::ignored::Ignored;

#[derive(newtype_derive::Measure, Debug, Default)]
struct Level {
    directories: Vec<Location>,
    sources: Vec<Location>,
}

#[derive(Debug)]
pub struct Gathering<'files, Held> {
    holding: Holding,
    files: &'files Held,
}

impl<Held: Files> Gathering<'_, Held> {
    pub fn read<Read>(
        files: &Held,
        working: &Location,
        roots: &[Location],
        built: impl FnOnce(Holding) -> Read,
    ) -> Read {
        let given = roots.iter().map(|root| working.join(root));
        built(Walk::stepped(Gathering { holding: Holding::default(), files }, given).holding)
    }

    pub fn named(files: &Held, paths: &[Location]) -> BTreeMap<Location, Result<Text, FileFailure>> {
        paths.iter().map(|path| (path.clone(), files.read_text(path))).collect()
    }

    fn listed(files: &Held, top: &Location) -> Vec<Location> {
        let first = Level { directories: vec![top.clone()], sources: Vec::new() };
        let levels = iter::successors(Some(first), |level| {
            level.directories.first().map(|_entering| {
                let entered = level.directories.iter().map(|directory| Gathering::entered(files, directory));
                Measure::total(entered)
            })
        });
        levels.flat_map(|level| level.sources).collect()
    }

    fn entered(files: &Held, directory: &Location) -> Level {
        let entries = files.entries(directory).ignoring(Ignored::Unlisted).unwrap_or_default();
        match Reads::entered(&entries) {
            Reading::Passed => Level::default(),
            Reading::Read => Measure::total(entries.into_iter().map(|entry| Level::of(files.kind(&entry), entry))),
        }
    }
}

impl Level {
    fn of(kind: Kind, entry: Location) -> Level {
        match (kind, Reads::file(&entry)) {
            (Kind::Directory, _) => Level { directories: vec![entry], sources: Vec::new() },
            (Kind::File, Reading::Read) => Level { directories: Vec::new(), sources: vec![entry] },
            _unread => Level::default(),
        }
    }
}

impl<'files, Held: Files> Stepping for Gathering<'files, Held> {
    type Item = Location;

    fn stepped(self, joined: Location) -> Gathering<'files, Held> {
        let Gathering { holding, files } = self;
        let found = files.canonical(&joined);
        let walked: Vec<Location> = match found.as_ref() {
            Ok(canonical) => {
                let documents = Rooted::every().into_iter().map(|document| canonical.join(document));
                let below = Gathering::listed(files, canonical).into_iter().chain(documents);
                Reads::above(canonical).into_iter().chain(below).collect()
            }
            Err(_unfound) => Vec::new(),
        };
        let read = Gathering::named(files, &walked);
        Gathering { holding: holding.added(read).rooted(&joined, found), files }
    }
}
