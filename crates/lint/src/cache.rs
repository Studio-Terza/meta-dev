use std::collections::BTreeMap;
use std::fmt;

use digest_ports::{Digested, Hex};
use file_ports::{Bytes, FileFailure, Files, Location, Text};
use invariants::Ignoring;
use json_ports::{Json, JsonFailure};
use newtype::{Newtype, Wrapping};
use newtype_derive::Newtype;
use sqlite_ports::Described;
use store_ports::StoreFailure;
use syntax::{Holding, Judged};

use crate::ignored::Ignored;
use crate::root::Root;

#[derive(Debug)]
pub struct Cache<'run> {
    working: &'run Root,
    root: Root,
}

#[derive(Newtype, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cached(Location);

#[derive(Debug)]
pub struct Filing {
    directory: Location,
    path: Cached,
    shown: Cached,
    text: Text,
}

#[derive(Debug, thiserror::Error)]
pub enum Drift {
    #[error(
        "{0}: the query cache misses or differs from what the schema describes; rerun with design lint --record-queries"
    )]
    Stale(Filing),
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
        self.0.display().fmt(formatter)
    }
}

impl fmt::Display for Filing {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.shown.fmt(formatter)
    }
}

impl Filing {
    fn filed(self, files: &impl Files) -> Option<Drift> {
        let made = files.create_directories(&self.directory);
        match made.and_then(|_made| files.write(&self.path.0, Bytes::from(self.text.read()))) {
            Ok(_filed) => None,
            Err(source) => Some(Drift::Unfiled { path: self.shown, source }),
        }
    }
}

impl Drift {
    pub fn settled(self, files: &impl Files) -> Option<Drift> {
        match self {
            Drift::Stale(filing) => filing.filed(files),
            Drift::Orphan(_) | Drift::Undescribed(_) | Drift::Unrendered(_) | Drift::Unfiled { .. } => Some(self),
        }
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

    pub fn compared(&self, holding: &Holding, judged: &Judged) -> Vec<Drift> {
        let described = holding.text(&self.schema().0).map(|schema| self.wanted(schema, judged));
        match described {
            Some(Ok(wanted)) => self.drifted(holding, wanted),
            Some(Err(drift)) => vec![drift],
            None => Vec::new(),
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

    fn drifted(&self, holding: &Holding, wanted: BTreeMap<Cached, Text>) -> Vec<Drift> {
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
        wanted
            .into_iter()
            .filter(|(path, text)| held.get(path).map(|kept| kept.read()) != Some(text.read()))
            .map(|(path, text)| (self.shown(&path), path, text))
            .map(|(shown, path, text)| Drift::Stale(Filing { directory: directory.clone(), path, shown, text }))
            .chain(orphans)
            .collect()
    }
}
