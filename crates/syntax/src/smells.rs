use std::collections::BTreeSet;
use std::fmt;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use file_ports::Files;
use invariants::Ignoring;
use toml_ports::Toml;

use crate::failure::Failure;
use crate::finding::Findings;
use crate::ignored::Ignored;
use crate::tree::Tree;

#[derive(Debug, Default, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Smells {
    #[serde(default)]
    smell: Vec<Smell>,
}

#[derive(Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct Smell {
    owner: String,
    words: String,
    path: PathBuf,
    item: String,
    fixed: Option<NonZeroU32>,
}

#[derive(Debug)]
enum Standing {
    Fixed(NonZeroU32),
    Gone,
    Flagged(BTreeSet<&'static str>),
}

#[derive(Debug)]
pub(crate) struct Smelled {
    smell: Smell,
    shown: Arc<Path>,
    standing: Standing,
}

impl Smells {
    const FILE: &'static str = "smells.toml";

    pub(crate) fn read(files: &impl Files, tree: &Tree) -> Result<Smells, Failure> {
        let path = tree.root().join(Smells::FILE);
        let text = files.read_text(&path).ignoring(Ignored::Unsmelled);
        let parsed = text.map(|read| Toml::read(read.as_ref()));
        parsed
            .unwrap_or_else(|| Ok(Smells::default()))
            .map_err(|source| Failure::Manifest { path: tree.shown(&path).to_path_buf(), source })
    }

    pub(crate) fn judged(self, tree: &Tree, findings: &Findings) -> Vec<Smelled> {
        let judged = |smell: Smell| {
            let real = tree.root().join(&smell.path);
            let shown = tree.shown(&real);
            let standing = match (smell.fixed, tree.below(&real).next()) {
                (Some(pull), _) => Standing::Fixed(pull),
                (None, None) => Standing::Gone,
                (None, Some(_present)) => Standing::Flagged(findings.flagging(&shown)),
            };
            Smelled { smell, shown, standing }
        };
        self.smell.into_iter().map(judged).collect()
    }
}

impl fmt::Display for Smelled {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Smelled { smell, shown, standing } = self;
        write!(formatter, "smell {} {} (owner {}, {:?}): ", shown.display(), smell.item, smell.owner, smell.words)?;
        match standing {
            Standing::Fixed(pull) => write!(formatter, "fixed by #{pull}"),
            Standing::Gone => formatter.write_str("no longer in the workspace"),
            Standing::Flagged(headlines) => match headlines.first() {
                Some(_) => {
                    write!(formatter, "flagged by {}", headlines.iter().copied().collect::<Vec<&str>>().join("; "))
                }
                None => formatter.write_str("no lint flags it"),
            },
        }
    }
}
