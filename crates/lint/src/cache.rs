use std::collections::BTreeMap;

use digest_ports::Digested;
use file_ports::{Bytes, FileFailure, Filed, Files, Location, Text};
use invariants::Ignoring;
use json_ports::{Json, JsonFailure};
use sqlite_ports::Described;
use store_ports::StoreFailure;
use workspace::Holding;

use crate::ignored::Ignored;
use crate::judged::Judged;
use crate::root::Root;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recording {
    Checked,
    Recorded,
}

#[derive(strum::Display, Clone, Copy, Debug, PartialEq, Eq)]
enum Placed {
    #[strum(serialize = ".sqlx")]
    Queries,
    #[strum(serialize = "crates/design-messages/src/schema.sql")]
    Schema,
}

#[derive(derive_more::Display)]
#[display("query-{_0}.json")]
struct Entered(Digested);

#[derive(Debug)]
pub struct Cache<'run> {
    working: &'run Root,
    root: Root,
}

#[derive(Debug)]
pub struct Filing {
    path: Location,
    text: Text,
}

#[derive(Debug)]
pub struct Compared<'run> {
    pub cache: Cache<'run>,
    pub drifts: Vec<Drift>,
    pub filings: Vec<Filing>,
}

#[derive(Debug, thiserror::Error)]
pub enum Drift {
    #[error(
        "{0}: the query cache misses or differs from what the schema describes; rerun with design lint --record-queries"
    )]
    Stale(Location),
    #[error("{0}: the query cache holds a query no code asks for; remove it")]
    Orphan(Location),
    #[error("cannot describe the store's queries: {0}")]
    Undescribed(#[from] StoreFailure),
    #[error("cannot render a cached query: {0}")]
    Unrendered(#[from] JsonFailure),
    #[error("cannot write {path}: {source}")]
    Unfiled { path: Location, source: FileFailure },
}

impl From<Placed> for Location {
    fn from(placed: Placed) -> Location {
        Location::from(&Text::told(&placed))
    }
}

impl Filing {
    pub fn filed(&self, files: &impl Files, cache: &Cache<'_>) -> Result<Filed, Drift> {
        let made = files.create_directories(&cache.placed(Placed::Queries));
        made.and_then(|_made| files.write(&self.path, Bytes::from(&self.text)))
            .map_err(|source| Drift::Unfiled { path: cache.shown(&self.path), source })
    }
}

impl<'run> Cache<'run> {
    pub fn new(working: &'run Root, root: &Root) -> Cache<'run> {
        Cache { working, root: working.joined(root) }
    }

    pub fn named(&self, files: &impl Files) -> Vec<Location> {
        let listed = files.entries(&self.placed(Placed::Queries)).ignoring(Ignored::Uncached).unwrap_or_default();
        listed.into_iter().chain([self.placed(Placed::Schema)]).collect()
    }

    fn placed(&self, placed: Placed) -> Location {
        self.root.at(|at| at.join(placed))
    }

    fn shown(&self, path: &Location) -> Location {
        let inside = self.working.at(|at| path.strip_prefix(at)).ignoring(Ignored::Outside);
        inside.unwrap_or_else(|| path.clone())
    }

    pub fn compared(self, holding: &Holding, judged: &Judged, recording: Recording) -> Compared<'run> {
        let described = holding.text(&self.placed(Placed::Schema)).map(|schema| self.wanted(schema, judged));
        match described {
            Some(Ok(wanted)) => self.recorded(holding, wanted, recording),
            Some(Err(drift)) => Compared { cache: self, drifts: vec![drift], filings: Vec::new() },
            None => Compared { cache: self, drifts: Vec::new(), filings: Vec::new() },
        }
    }

    fn wanted(&self, schema: &Text, judged: &Judged) -> Result<BTreeMap<Location, Text>, Drift> {
        let directory = self.placed(Placed::Queries);
        let asked: Vec<&Text> = judged.queries().iter().collect();
        let described = Described::all(schema, &asked)?;
        asked
            .iter()
            .zip(&described)
            .map(|(query, entry)| {
                let entered = Text::told(&Entered(Digested::of(query)));
                Ok((directory.join(entered.as_ref()), Json::Pretty.written(entry)?))
            })
            .collect()
    }

    fn recorded(self, holding: &Holding, wanted: BTreeMap<Location, Text>, recording: Recording) -> Compared<'run> {
        let directory = self.placed(Placed::Queries);
        let held: BTreeMap<&Location, &Text> = holding
            .below(&directory)
            .filter(|path| path.parent().as_ref() == Some(&directory))
            .filter_map(|path| holding.text(path).map(|text| (path, text)))
            .collect();
        let orphans: Vec<Drift> = held
            .keys()
            .filter(|path| !wanted.contains_key(**path))
            .map(|path| Drift::Orphan(self.shown(path)))
            .collect();
        let stale = wanted.into_iter().filter(|(path, text)| held.get(path) != Some(&text));
        let (drifts, filings): (Vec<Drift>, Vec<Filing>) = match recording {
            Recording::Checked => (stale.map(|(path, _text)| Drift::Stale(self.shown(&path))).collect(), Vec::new()),
            Recording::Recorded => (Vec::new(), stale.map(|(path, text)| Filing { path, text }).collect()),
        };
        Compared { cache: self, drifts: drifts.into_iter().chain(orphans).collect(), filings }
    }
}
