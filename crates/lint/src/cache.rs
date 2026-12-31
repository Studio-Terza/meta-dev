use std::collections::BTreeMap;
use std::fmt;

use file_ports::{Bytes, FileFailure, Files, Location, Text};
use invariants::Ignoring;
use json_ports::{Json, JsonFailure};
use sqlite_ports::Described;
use store_ports::StoreFailure;

use crate::ignored::Ignored;

#[derive(Debug)]
pub(crate) struct Cache<'run> {
    root: &'run Location,
}

#[derive(Debug)]
pub(crate) struct Filing {
    path: Location,
    text: Text,
}

#[derive(Debug, thiserror::Error)]
pub(crate) enum Drift {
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
}

impl fmt::Display for Filing {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.path.display().fmt(formatter)
    }
}

impl Drift {
    pub(crate) fn settled(self, files: &impl Files) -> Option<Drift> {
        let Drift::Stale(Filing { path, text }) = self else { return Some(self) };
        let made = files.create_directories(&path.parent().unwrap_or_default());
        match made.and_then(|_made| files.write(&path, Bytes::from(&text))) {
            Ok(_filed) => None,
            Err(source) => Some(Drift::Unfiled { path, source }),
        }
    }
}

impl Cache<'_> {
    const DIRECTORY: &'static str = ".sqlx";
    const SCHEMA: &'static str = "crates/design-messages/src/schema.sql";

    pub(crate) fn new(root: &Location) -> Cache<'_> {
        Cache { root }
    }

    pub(crate) fn schema(&self, files: &impl Files) -> Option<Text> {
        files.read_text(&self.root.join(Cache::SCHEMA)).ignoring(Ignored::Uncached)
    }

    pub(crate) fn drifted(&self, files: &impl Files, described: &[Described]) -> Result<Vec<Drift>, Drift> {
        let directory = self.root.join(Cache::DIRECTORY);
        let rendered = described.iter().map(|entry| {
            let text = Text::new(format!("{}\n", Json::Pretty.written(entry)?));
            Ok((directory.join(entry.cached()), text))
        });
        let wanted = rendered.collect::<Result<BTreeMap<Location, Text>, JsonFailure>>()?;
        let kept = files.entries(&directory).ignoring(Ignored::Uncached).unwrap_or_default();
        let orphans: Vec<Drift> =
            kept.into_iter().filter(|path| !wanted.contains_key(path)).map(Drift::Orphan).collect();
        let stale = wanted
            .into_iter()
            .filter(|(path, text)| files.read_text(path).ignoring(Ignored::Uncached).as_ref() != Some(text));
        Ok(stale.map(|(path, text)| Drift::Stale(Filing { path, text })).chain(orphans).collect())
    }
}
