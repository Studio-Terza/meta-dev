use std::collections::BTreeMap;
use std::fmt;

use file_ports::{Bytes, FileFailure, Filed, Files, Location, Root, Text};
use git_ports::Homed;
use invariants::Ignoring;
use json_ports::{Json, JsonFailure};
use sqlite_ports::Described;
use store_ports::StoreFailure;
use syntax::{Holding, Judged, Kept};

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
        made.and_then(|_made| files.write(&self.path, Bytes::from(&self.text)))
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
        Cache { working: Root::from(working.clone()), root: Root::from(working.join(root.clone()).normalized()) }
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
        match judged.described(holding, &self.schema()) {
            Some(Ok(described)) => match self.drifted(holding, &described) {
                Ok(drifts) => drifts,
                Err(failure) => vec![Drift::from(failure)],
            },
            Some(Err(failure)) => vec![Drift::from(failure)],
            None => Vec::new(),
        }
    }

    fn drifted(&self, holding: &Holding, described: &[Described]) -> Result<Vec<Drift>, JsonFailure> {
        let directory = self.directory();
        let rendered = described.iter().map(|entry| {
            let text = Text::new(format!("{}\n", Json::Pretty.written(entry)?));
            Ok((directory.join(entry.cached()), text))
        });
        let wanted = rendered.collect::<Result<BTreeMap<Location, Text>, JsonFailure>>()?;
        let paths = holding.names(&directory).into_iter().map(|name| directory.join(name.to_string()));
        let orphans: Vec<Drift> = paths
            .filter(|path| holding.kept(path, &Text::default()) != Kept::Unread && !wanted.contains_key(path))
            .map(|path| Drift::Orphan(self.working.relative(&path)))
            .collect();
        let stale =
            wanted.into_iter().filter(|(path, text)| holding.kept(path, text) != Kept::Same).map(|(path, text)| {
                let shown = self.working.relative(&path);
                Drift::Stale(Filing { directory: directory.clone(), path, shown, text })
            });
        Ok(stale.chain(orphans).collect())
    }
}
