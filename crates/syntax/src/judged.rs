use std::collections::BTreeSet;
use std::io::{self, Write};

use file_ports::Location;
use json_ports::Json;
use pipeline::Measure;

use crate::audit::Audit;
use crate::failure::Failure;
use crate::finding::Findings;
use crate::lints::QueryFacts;
use crate::pool::Pool;
use crate::reading::Reader;
use crate::smells::{Half, Smelled, Smells};
use crate::spent::{Spent, Stage};
use crate::tree::{Holding, Rooted, Tree};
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

    pub(crate) fn found(findings: Findings, queries: QueryFacts) -> Judged {
        Judged { findings, queries, ..Judged::default() }
    }

    pub(crate) fn timed(spent: Spent) -> Judged {
        Judged { spent, ..Judged::default() }
    }

    fn tree(holding: &Holding, working: &Location, root: &Location, shown: Shown) -> Judged {
        let mut spent = Spent::default();
        let found = spent.timed(Stage::Find, || {
            Tree::of(holding, working, root).and_then(|tree| Workspace::found(&tree).map(|workspace| (tree, workspace)))
        });
        match found {
            Ok((tree, workspace)) => {
                let packages = workspace.packages().to_vec();
                let judged = Reader::new(&tree).read(workspace.into_roots()).judged(&packages);
                let asked = match shown {
                    Shown::Smells(half) => Some(half),
                    Shown::Gate | Shown::Timings => None,
                };
                let (smelled, unread) =
                    match asked.map(|half| tree.rooted(holding, Rooted::Smells).map(|smells| (half, smells))) {
                        Some(Ok((half, smells))) => (Smells::judged(smells, half, &tree, &judged.findings), None),
                        Some(Err(failure)) => (Vec::new(), Some(failure)),
                        None => (Vec::new(), None),
                    };
                let audited = match tree.rooted::<Audit>(holding, Rooted::Audit) {
                    Ok(audit) => audit.unplaced(&tree),
                    Err(failure) => vec![failure],
                };
                let failures = unread.into_iter().chain(audited).collect();
                judged.joined(Judged { smelled, spent, ..Judged::failed(failures) })
            }
            Err(failure) => Judged { spent, ..Judged::failed(vec![failure]) },
        }
    }

    #[must_use]
    pub fn queries(&self) -> &BTreeSet<String> {
        self.queries.queries()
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
