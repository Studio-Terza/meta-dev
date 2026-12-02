use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use digest_ports::{Digested, Hex};
use file_ports::{Bytes, FileFailure, Files, Kind};
use invariants::Ignoring;
use json_ports::{Json, JsonFailure};
use sqlite_ports::Described;
use store_ports::StoreFailure;

use super::ignored::Ignored;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recording {
    Checked,
    Recorded,
}

#[derive(Debug)]
pub struct Cache<'run, F> {
    files: &'run F,
    working: &'run Path,
    root: PathBuf,
}

#[derive(Debug, thiserror::Error)]
pub enum Drift {
    #[error("{}: the query cache misses or differs from what the schema describes; rerun with design lint --record-queries", .0.display())]
    Stale(PathBuf),
    #[error("{}: the query cache holds a query no code asks for; remove it", .0.display())]
    Orphan(PathBuf),
    #[error("cannot describe the store's queries: {0}")]
    Undescribed(#[from] StoreFailure),
    #[error("cannot render a cached query: {0}")]
    Unrendered(#[from] JsonFailure),
    #[error("cannot read or write {}: {source}", path.display())]
    Unfiled { path: PathBuf, source: FileFailure },
}

impl<'run, F: Files> Cache<'run, F> {
    const DIRECTORY: &'static str = ".sqlx";
    const SCHEMA: &'static str = "crates/design-messages/src/schema.sql";

    pub fn new(files: &'run F, working: &'run Path, root: &Path) -> Cache<'run, F> {
        Cache { files, working, root: working.join(root) }
    }

    fn shown(&self, path: &Path) -> PathBuf {
        path.strip_prefix(self.working).ignoring(Ignored::Outside).unwrap_or(path).to_path_buf()
    }

    pub fn drifts(&self, queries: &BTreeSet<String>, recording: Recording) -> Vec<Drift> {
        let schema = self.root.join(Cache::<F>::SCHEMA);
        let held = Some(&schema).filter(|path| self.files.kind(path) == Kind::File);
        held.map_or_default(|path| match self.compared(path, queries, recording) {
            Ok(drifts) => drifts,
            Err(drift) => vec![drift],
        })
    }

    fn compared(&self, schema: &Path, queries: &BTreeSet<String>, recording: Recording) -> Result<Vec<Drift>, Drift> {
        let directory = self.root.join(Cache::<F>::DIRECTORY);
        let read = |path: &Path| {
            let text =
                self.files.read_text(path).map_err(|source| Drift::Unfiled { path: self.shown(path), source })?;
            Ok::<String, Drift>(AsRef::<str>::as_ref(&text).to_owned())
        };
        let asked: Vec<&str> = queries.iter().map(String::as_str).collect();
        let described = Described::all(&read(schema)?, &asked)?;
        let wanted = asked
            .iter()
            .zip(&described)
            .map(|(query, entry)| {
                let name = format!("query-{}.json", Hex::encoded(Digested::of(query.as_bytes()).bytes()));
                Ok((directory.join(name), format!("{}\n", Json::Pretty.written(entry)?)))
            })
            .collect::<Result<BTreeMap<PathBuf, String>, Drift>>()?;
        let listed = self.files.entries(&directory).ignoring(Ignored::Uncached).unwrap_or_default();
        let held =
            listed.iter().map(|path| Ok((path.clone(), read(path)?))).collect::<Result<BTreeMap<_, _>, Drift>>()?;
        let stale = wanted.iter().filter(|(path, text)| held.get(*path) != Some(*text));
        let orphans =
            held.keys().filter(|path| !wanted.contains_key(*path)).map(|path| Drift::Orphan(self.shown(path)));
        let unrecorded = stale.filter_map(|(path, text)| match recording {
            Recording::Checked => Some(Drift::Stale(self.shown(path))),
            Recording::Recorded => {
                let made = self.files.create_directories(&directory);
                match made.and_then(|_made| self.files.write(path, Bytes::from(text.as_str()))) {
                    Ok(_filed) => None,
                    Err(source) => Some(Drift::Unfiled { path: self.shown(path), source }),
                }
            }
        });
        Ok(unrecorded.chain(orphans).collect())
    }
}
