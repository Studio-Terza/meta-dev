use std::collections::BTreeMap;
use std::fmt;

use file_ports::{Bytes, FileFailure, Files, Location, Text};
use json_ports::Json;
use sqlite_ports::Described;

use crate::failure::Failure;

#[derive(Debug)]
pub(crate) struct Cache<'run> {
    root: &'run Location,
}

#[derive(Debug)]
pub(crate) enum Drift {
    Stale { path: Location, text: Text },
    Orphan(Location),
}

impl fmt::Display for Drift {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Drift::Stale { path, .. } => writeln!(
                formatter,
                "{}: the query cache misses or differs from what the schema describes; rerun with design lint \
                 --record-queries",
                path.display()
            ),
            Drift::Orphan(path) => writeln!(
                formatter,
                "{}: the query cache holds a query no code asks for; remove it",
                path.display()
            ),
        }
    }
}

impl Drift {
    pub(crate) fn settled(self, files: &impl Files) -> Result<Option<Drift>, FileFailure> {
        match self {
            Drift::Stale { path, text } => files.write(&path, Bytes::from(&text)).map(|_filed| None),
            Drift::Orphan(path) => Ok(Some(Drift::Orphan(path))),
        }
    }
}

impl Cache<'_> {
    const DIRECTORY: &'static str = ".sqlx";
    const SCHEMA: &'static str = "crates/design-messages/src/schema.sql";

    pub(crate) fn new(root: &Location) -> Cache<'_> {
        Cache { root }
    }

    pub(crate) fn schema(&self, files: &impl Files) -> Result<Text, FileFailure> {
        files.read_text(&self.root.join(Cache::SCHEMA))
    }

    pub(crate) fn drifted(&self, files: &impl Files, described: &[Described]) -> Result<Vec<Drift>, Failure> {
        let directory = self.root.join(Cache::DIRECTORY);
        let rendered = described.iter().map(|entry| {
            let text = Text::new(format!("{}\n", Json::Pretty.written(entry)?));
            Ok((directory.join(entry.cached()), text))
        });
        let wanted = rendered.collect::<Result<BTreeMap<Location, Text>, Failure>>()?;
        let read = files.entries(&directory)?.into_iter().map(|path| Ok((path.clone(), files.read_text(&path)?)));
        let kept = read.collect::<Result<BTreeMap<Location, Text>, Failure>>()?;
        let orphans: Vec<Drift> =
            kept.keys().filter(|path| !wanted.contains_key(path)).cloned().map(Drift::Orphan).collect();
        let stale = wanted.into_iter().filter(|(path, text)| kept.get(path) != Some(text));
        Ok(stale.map(|(path, text)| Drift::Stale { path, text }).chain(orphans).collect())
    }
}
