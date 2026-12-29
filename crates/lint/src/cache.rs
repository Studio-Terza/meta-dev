use std::collections::BTreeMap;
use std::fmt;

use digest_ports::{Digested, Hex};
use file_ports::{Bytes, FileFailure, Filed, Files, Location, Root, Text};
use git_ports::Homed;
use invariants::Ignoring;
use json_ports::{Json, JsonFailure};
use sqlite_ports::Described;
use store_ports::StoreFailure;
use syntax::{Holding, Judged};

use crate::ignored::Ignored;

#[derive(Debug)]
pub struct Cache {
    working: Root,
    root: Root,
}

#[derive(Debug)]
pub struct Filing {
    directory: Location,
    path: Location,
    shown: Location,
    text: Text,
}

#[derive(Debug, thiserror::Error)]
pub enum Drift {
    #[error(
        "{0}: the query cache misses or differs from what the schema describes; rerun with design lint --record-queries"
    )]
    Stale(Filing),
    #[error("{path}: the query cache holds a query no code asks for; remove it", path = .0.display())]
    Orphan(Location),
    #[error("cannot describe the store's queries: {0}")]
    Undescribed(#[from] StoreFailure),
    #[error("cannot render a cached query: {0}")]
    Unrendered(#[from] JsonFailure),
    #[error("cannot write {path}: {source}", path = path.display())]
    Unfiled { path: Location, source: FileFailure },
    #[error(transparent)]
    Homed(Homed),
}

impl fmt::Display for Filing {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.shown.display().fmt(formatter)
    }
}

impl Filing {
    fn filed(self, files: &impl Files) -> Result<Filed, Drift> {
        let made = files.create_directories(&self.directory);
        made.and_then(|_made| files.write(&self.path, Bytes::from(self.text.read())))
            .map_err(|source| Drift::Unfiled { path: self.shown, source })
    }
}

impl Drift {
    pub fn settled(self, files: &impl Files) -> Result<Filed, Drift> {
        match self {
            Drift::Stale(filing) => filing.filed(files),
            Drift::Orphan(_)
            | Drift::Undescribed(_)
            | Drift::Unrendered(_)
            | Drift::Unfiled { .. }
            | Drift::Homed(_) => Err(self),
        }
    }
}

impl Cache {
    const DIRECTORY: &'static str = ".sqlx";
    const SCHEMA: &'static str = "crates/design-messages/src/schema.sql";

    pub fn new(working: &Location, root: &Location) -> Cache {
        Cache { working: Root::from(working.clone()), root: Root::from(working.join(root).normalized()) }
    }

    pub fn named(&self, files: &impl Files) -> Vec<Location> {
        let listed = files.entries(&self.directory()).ignoring(Ignored::Uncached).unwrap_or_default();
        listed.into_iter().chain([self.schema()]).collect()
    }

    fn directory(&self) -> Location {
        self.root.joined(&Location::from(Cache::DIRECTORY))
    }

    fn schema(&self) -> Location {
        self.root.joined(&Location::from(Cache::SCHEMA))
    }

    pub fn compared(&self, holding: &Holding, judged: &Judged) -> Vec<Drift> {
        let schema = holding.text(&self.schema()).map(|text| Text::new(text.to_owned()));
        let described = schema.map(|text| self.wanted(&text, judged));
        match described {
            Some(Ok(wanted)) => self.drifted(holding, wanted),
            Some(Err(drift)) => vec![drift],
            None => Vec::new(),
        }
    }

    fn wanted(&self, schema: &Text, judged: &Judged) -> Result<BTreeMap<Location, Text>, Drift> {
        let directory = self.directory();
        let asked: Vec<&str> = judged.queries().iter().map(String::as_str).collect();
        let described = Described::all(schema.read(), &asked)?;
        asked
            .iter()
            .zip(&described)
            .map(|(query, entry)| {
                let name = format!("query-{}.json", Hex::encoded(Digested::of(query.as_bytes()).bytes()));
                Ok((directory.join(name), Text::new(format!("{}\n", Json::Pretty.written(entry)?))))
            })
            .collect()
    }

    fn drifted(&self, holding: &Holding, wanted: BTreeMap<Location, Text>) -> Vec<Drift> {
        let directory = self.directory();
        let paths: Vec<Location> = holding.names(&directory).iter().map(|name| directory.join(name)).collect();
        let held: BTreeMap<&Location, &str> =
            paths.iter().filter_map(|path| holding.text(path).map(|text| (path, text))).collect();
        let orphans: Vec<Drift> = held
            .keys()
            .filter(|path| !wanted.contains_key(**path))
            .map(|path| Drift::Orphan(self.working.relative(path)))
            .collect();
        wanted
            .into_iter()
            .filter(|(path, text)| held.get(path).copied() != Some(text.read()))
            .map(|(path, text)| (self.working.relative(&path), path, text))
            .map(|(shown, path, text)| Drift::Stale(Filing { directory: directory.clone(), path, shown, text }))
            .chain(orphans)
            .collect()
    }
}
