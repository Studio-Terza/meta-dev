use std::io::{self, Write};

use file_ports::Location;
use json_ports::Json;
use pipeline::Measure;
use sqlite_ports::Described;
use store_ports::StoreFailure;

use crate::audit::Audit;
use crate::failure::Failure;
use crate::finding::Findings;
use crate::lints::QueryFacts;
use crate::pool::Pool;
use crate::reading::Reader;
use crate::smells::{Half, Smelled, Smells};
use crate::spent::{Spent, Stage};
use crate::tree::{Holding, Rooted, Site, Tree};
use crate::walk::Walker;
use crate::workspace::Workspace;

pipeline::measured! {
    #[derive(Debug)]
    pub struct Judged {
        failures: Vec<Failure>,
        findings: Findings,
        queries: QueryFacts,
        smelled: Vec<Smelled>,
        spent: Spent,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Clean,
    Violations,
    Refused,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    Gate,
    Timings,
    Smells(Half),
}

impl From<QueryFacts> for Judged {
    fn from(queries: QueryFacts) -> Judged {
        Judged { queries, ..Judged::default() }
    }
}

impl Judged {
    #[must_use]
    pub fn read(holding: &Holding, working: &Location, roots: &[Location], shown: Shown) -> Judged {
        let run = || {
            let mut judged = Judged::default();
            let whole = judged.spent.timed(Stage::Run, || {
                Judged::total(roots.iter().map(|root| Judged::tree(holding, working, root, shown)))
            });
            judged.joined(whole)
        };
        match Pool::installed(run) {
            Ok(judged) => judged,
            Err(failure) => Judged::failed(vec![failure]),
        }
    }

    pub(crate) fn failed(failures: Vec<Failure>) -> Judged {
        Judged { failures, ..Judged::default() }
    }

    pub(crate) fn found(findings: Findings) -> Judged {
        Judged { findings, ..Judged::default() }
    }

    pub(crate) fn timed(spent: Spent) -> Judged {
        Judged { spent, ..Judged::default() }
    }

    fn tree(holding: &Holding, working: &Location, root: &Location, shown: Shown) -> Judged {
        let mut spent = Spent::default();
        let found = spent.timed(Stage::Find, || -> Result<(Site, Tree, Workspace), Failure> {
            let site = Site::of(holding, working, root)?;
            let tree = Tree::of(holding, &site)?;
            let workspace = tree.workspace(&site)?;
            Ok((site, tree, workspace))
        });
        match found {
            Ok((site, tree, workspace)) => {
                let judged = workspace.judged(&Reader::new(&tree, &site));
                let asked = match shown {
                    Shown::Smells(half) => Some(half),
                    Shown::Gate | Shown::Timings => None,
                };
                let (smelled, unread) = match asked
                    .map(|half| site.document(holding, Rooted::Smells).map(|smells| (half, smells)))
                {
                    Some(Ok((half, smells))) => (Smells::judged(smells, half, &tree, &site, &judged.findings), None),
                    Some(Err(failure)) => (Vec::new(), Some(failure)),
                    None => (Vec::new(), None),
                };
                let audited = match site.document::<Audit>(holding, Rooted::Audit) {
                    Ok(audit) => audit.unplaced(&tree, &site),
                    Err(failure) => vec![failure],
                };
                let failures = unread.into_iter().chain(audited).collect();
                judged.joined(Judged { smelled, spent, ..Judged::failed(failures) })
            }
            Err(failure) => Judged { spent, ..Judged::failed(vec![failure]) },
        }
    }

    #[must_use]
    pub fn described(&self, holding: &Holding, schema: &Location) -> Option<Result<Vec<Described>, StoreFailure>> {
        self.queries.described(holding, schema)
    }

    pub fn written(self, shown: Shown, out: &mut impl Write, err: &mut impl Write) -> io::Result<Verdict> {
        let Judged { failures, findings, smelled, spent, .. } = self;
        let mut said: Vec<String> = failures.iter().map(ToString::to_string).collect();
        said.sort();
        said.iter().map(|failure| writeln!(err, "{failure}")).find(Result::is_err).transpose()?;
        let told = findings.written(&Walker::headlines(), err)?;
        let encoded = |smell: &Smelled| Json::Compact.written(smell).map_err(io::Error::other);
        smelled.iter().map(|smell| writeln!(out, "{}", encoded(smell)?)).find(Result::is_err).transpose()?;
        let decided = match (said.first(), told.any()) {
            (Some(_failed), _) => Verdict::Refused,
            (None, Some(_told)) => Verdict::Violations,
            (None, None) => Verdict::Clean,
        };
        match shown {
            Shown::Timings => spent.written(out).map(|_| decided),
            Shown::Gate | Shown::Smells(_) => Ok(decided),
        }
    }
}
