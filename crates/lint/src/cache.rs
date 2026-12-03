use std::collections::BTreeMap;
use std::fmt;

use digest_ports::{Digested, Hex};
use file_ports::{Bytes, FileFailure, Filed, Files, Location, Text};
use invariants::Ignoring;
use json_ports::{Json, JsonFailure};
use newtype::{Newtype, Wrapping};
use sqlite_ports::Described;
use store_ports::StoreFailure;
use syntax::{Holding, Judged};

use crate::ignored::Ignored;
use crate::root::Root;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recording {
    Checked,
    Recorded,
}

#[derive(Debug)]
pub struct Cache<'run> {
    working: &'run Root,
    root: Root,
}

#[derive(Newtype, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cached(Location);

#[derive(Debug)]
pub struct Filing {
    path: Cached,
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
    Stale(Cached),
    #[error("{0}: the query cache holds a query no code asks for; remove it")]
    Orphan(Cached),
    #[error("cannot describe the store's queries: {0}")]
    Undescribed(#[from] StoreFailure),
    #[error("cannot render a cached query: {0}")]
    Unrendered(#[from] JsonFailure),
    #[error("cannot write {path}: {source}")]
    Unfiled { path: Cached, source: FileFailure },
}

impl fmt::Display for Cached {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0.display())
    }
}

impl Filing {
    pub fn filed(&self, files: &impl Files, cache: &Cache<'_>) -> Result<Filed, Drift> {
        let made = files.create_directories(&cache.directory());
        made.and_then(|_made| files.write(&self.path.0, Bytes::from(self.text.read())))
            .map_err(|source| Drift::Unfiled { path: cache.shown(&self.path), source })
    }
}

impl<'run> Cache<'run> {
    const DIRECTORY: &'static str = ".sqlx";
    const SCHEMA: &'static str = "crates/design-messages/src/schema.sql";

    pub fn new(working: &'run Root, root: &Root) -> Cache<'run> {
        Cache { working, root: Root::new(working.inner().join(root.inner()).normalized()) }
    }

    pub fn named(&self, files: &impl Files) -> Vec<Location> {
        let listed = files.entries(&self.directory()).ignoring(Ignored::Uncached).unwrap_or_default();
        listed.into_iter().chain([self.schema().0]).collect()
    }

    fn directory(&self) -> Location {
        self.root.inner().join(Cache::DIRECTORY)
    }

    fn schema(&self) -> Cached {
        Cached(self.root.inner().join(Cache::SCHEMA))
    }

    fn shown(&self, path: &Cached) -> Cached {
        let inside = path.0.strip_prefix(self.working.inner()).ignoring(Ignored::Outside);
        Cached(inside.unwrap_or_else(|| path.0.clone()))
    }

    pub fn compared(self, holding: &Holding, judged: &Judged, recording: Recording) -> Compared<'run> {
        let described = holding.text(&self.schema().0).map(|schema| self.wanted(schema, judged));
        match described {
            Some(Ok(wanted)) => self.recorded(holding, wanted, recording),
            Some(Err(drift)) => Compared { cache: self, drifts: vec![drift], filings: Vec::new() },
            None => Compared { cache: self, drifts: Vec::new(), filings: Vec::new() },
        }
    }

    fn wanted(&self, schema: &Text, judged: &Judged) -> Result<BTreeMap<Cached, Text>, Drift> {
        let directory = self.directory();
        let asked: Vec<&str> = judged.queries().iter().map(String::as_str).collect();
        let described = Described::all(schema.read(), &asked)?;
        asked
            .iter()
            .zip(&described)
            .map(|(query, entry)| {
                let name = format!("query-{}.json", Hex::encoded(Digested::of(query.as_bytes()).bytes()));
                Ok((Cached(directory.join(name)), Text::new(format!("{}\n", Json::Pretty.written(entry)?))))
            })
            .collect()
    }

    fn recorded(self, holding: &Holding, wanted: BTreeMap<Cached, Text>, recording: Recording) -> Compared<'run> {
        let directory = self.directory();
        let held: BTreeMap<Cached, &Text> = holding
            .below(&directory)
            .filter(|path| path.parent().as_ref() == Some(&directory))
            .filter_map(|path| holding.text(path).map(|text| (Cached(path.clone()), text)))
            .collect();
        let orphans: Vec<Drift> = held
            .keys()
            .filter(|path| !wanted.contains_key(*path))
            .map(|path| Drift::Orphan(self.shown(path)))
            .collect();
        let stale =
            wanted.into_iter().filter(|(path, text)| held.get(path).map(|kept| kept.read()) != Some(text.read()));
        let (drifts, filings): (Vec<Drift>, Vec<Filing>) = match recording {
            Recording::Checked => (stale.map(|(path, _text)| Drift::Stale(self.shown(&path))).collect(), Vec::new()),
            Recording::Recorded => (Vec::new(), stale.map(|(path, text)| Filing { path, text }).collect()),
        };
        Compared { cache: self, drifts: drifts.into_iter().chain(orphans).collect(), filings }
    }
}
