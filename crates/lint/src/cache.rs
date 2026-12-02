use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;

use digest_ports::{Digested, Hex};
use file_ports::{Bytes, FileFailure, Files, Kind};
use invariants::Ignoring;
use json_ports::{Json, JsonFailure};
use newtype::{Newtype, Wrapping};
use sqlite_ports::Described;
use store_ports::StoreFailure;
use syntax::Judged;

use crate::ignored::Ignored;
use crate::root::Root;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recording {
    Checked,
    Recorded,
}

#[derive(Debug)]
pub struct Cache<'run, F> {
    files: &'run F,
    working: &'run Root,
    root: Root,
}

#[derive(Newtype, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cached(PathBuf);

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
    #[error("cannot read or write {path}: {source}")]
    Unfiled { path: Cached, source: FileFailure },
}

impl fmt::Display for Cached {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0.display())
    }
}

impl<'run, F: Files> Cache<'run, F> {
    const DIRECTORY: &'static str = ".sqlx";
    const SCHEMA: &'static str = "crates/design-messages/src/schema.sql";

    pub fn new(files: &'run F, working: &'run Root, root: &Root) -> Cache<'run, F> {
        Cache { files, working, root: Root::new(working.inner().join(root.inner())) }
    }

    fn shown(&self, path: &Cached) -> Cached {
        let inside = path.0.strip_prefix(self.working.inner()).ignoring(Ignored::Outside);
        Cached(inside.unwrap_or(&path.0).to_path_buf())
    }

    pub fn drifts(&self, judged: &Judged, recording: Recording) -> Vec<Drift> {
        let schema = Cached(self.root.inner().join(Cache::<F>::SCHEMA));
        let held = Some(&schema).filter(|path| self.files.kind(&path.0) == Kind::File);
        held.map_or_default(|path| match self.compared(path, judged, recording) {
            Ok(drifts) => drifts,
            Err(drift) => vec![drift],
        })
    }

    fn compared(&self, schema: &Cached, judged: &Judged, recording: Recording) -> Result<Vec<Drift>, Drift> {
        let directory = self.root.inner().join(Cache::<F>::DIRECTORY);
        let read = |path: &Cached| {
            let text =
                self.files.read_text(&path.0).map_err(|source| Drift::Unfiled { path: self.shown(path), source })?;
            Ok::<String, Drift>(text.read().to_owned())
        };
        let asked: Vec<&str> = judged.queries().iter().map(String::as_str).collect();
        let described = Described::all(&read(schema)?, &asked)?;
        let wanted = asked
            .iter()
            .zip(&described)
            .map(|(query, entry)| {
                let name = format!("query-{}.json", Hex::encoded(Digested::of(query.as_bytes()).bytes()));
                Ok((Cached(directory.join(name)), format!("{}\n", Json::Pretty.written(entry)?)))
            })
            .collect::<Result<BTreeMap<Cached, String>, Drift>>()?;
        let listed = self.files.entries(&directory).ignoring(Ignored::Uncached).unwrap_or_default();
        let held = listed
            .into_iter()
            .map(|path| {
                let cached = Cached(path);
                let text = read(&cached)?;
                Ok((cached, text))
            })
            .collect::<Result<BTreeMap<_, _>, Drift>>()?;
        let stale = wanted.iter().filter(|(path, text)| held.get(*path) != Some(*text));
        let orphans =
            held.keys().filter(|path| !wanted.contains_key(*path)).map(|path| Drift::Orphan(self.shown(path)));
        let unrecorded = stale.filter_map(|(path, text)| match recording {
            Recording::Checked => Some(Drift::Stale(self.shown(path))),
            Recording::Recorded => {
                let made = self.files.create_directories(&directory);
                match made.and_then(|_made| self.files.write(&path.0, Bytes::from(text.as_str()))) {
                    Ok(_filed) => None,
                    Err(source) => Some(Drift::Unfiled { path: self.shown(path), source }),
                }
            }
        });
        Ok(unrecorded.chain(orphans).collect())
    }
}
