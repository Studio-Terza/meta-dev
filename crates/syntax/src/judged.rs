use std::collections::BTreeSet;
use std::io::{self, Write};
use std::process::ExitCode;

use file_ports::Location;
use json_ports::Json;
use pipeline::Measure;

use crate::afforded::Afforded;
use crate::audit::Audit;
use crate::failure::Failure;
use crate::families::{Families, Family};
use crate::finding::{Finding, Findings};
use crate::lints::QueryFacts;
use crate::pool::Pool;
use crate::reading::{Read, Reader};
use crate::smells::{Half, Smelled, Smells};
use crate::spent::{Spent, Stage};
use crate::tree::{Holding, Rooted, Tree};
use crate::walk::{Facts, Walker};
use crate::workspace::Workspace;

pipeline::measured! {
    #[derive(Debug)]
    pub struct Judged {
        failures: Vec<Failure>,
        findings: Findings,
        queries: QueryFacts,
        families: Families,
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
    Families,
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
            Err(failure) => Judged::failed(failure),
        }
    }

    fn failed(failure: Failure) -> Judged {
        Judged { failures: vec![failure], ..Judged::default() }
    }

    fn tree(holding: &Holding, working: &Location, root: &Location, shown: Shown) -> Judged {
        let mut spent = Spent::default();
        let found = spent.timed(Stage::Find, || {
            Tree::of(holding, working, root).and_then(|tree| Workspace::found(&tree).map(|workspace| (tree, workspace)))
        });
        match found {
            Ok((tree, workspace)) => {
                let packages = workspace.packages().to_vec();
                let Read { failures: unparsed, mut facts, spent: reading } =
                    Reader::new(&tree).read(workspace.into_roots());
                let queries = facts.store_queries.asked();
                let resolved = facts.resolved(&mut spent);
                let afforded = spent.timed(Stage::Afford, || Afforded::of(&resolved));
                let families = match shown {
                    Shown::Families => Families::of(&afforded),
                    Shown::Gate | Shown::Timings | Shown::Smells(_) => Families::default(),
                };
                let judged = spent.timed(Stage::Judge, || Facts::judged(&afforded, &packages));
                let held = spent.timed(Stage::Reduce, || facts.findings(&packages));
                let findings = Findings::from(judged.into_iter().chain(held).collect::<Vec<Finding>>());
                let asked = match shown {
                    Shown::Smells(half) => Some(half),
                    Shown::Gate | Shown::Timings | Shown::Families => None,
                };
                let smelling = asked.map(|half| {
                    let read: Result<Smells, Failure> = tree.rooted(holding, Rooted::Smells);
                    read.and_then(|smells| Smells::judged(smells, half, &tree, &findings))
                });
                let (smelled, unread) = match smelling {
                    Some(Ok(smelled)) => (smelled, None),
                    Some(Err(failure)) => (Vec::new(), Some(failure)),
                    None => (Vec::new(), None),
                };
                let audited = match tree.rooted::<Audit>(holding, Rooted::Audit) {
                    Ok(audit) => audit.unplaced(&tree),
                    Err(failure) => vec![failure],
                };
                let failures = unparsed.into_iter().chain(unread).chain(audited).collect();
                Judged { failures, findings, queries, families, smelled, spent: spent.joined(reading) }
            }
            Err(failure) => Judged { spent, ..Judged::failed(failure) },
        }
    }

    #[must_use]
    pub fn queries(&self) -> &BTreeSet<String> {
        self.queries.queries()
    }

    #[must_use]
    pub fn families(self) -> Families {
        self.families
    }

    pub fn written(self, shown: Shown, out: &mut impl Write, err: &mut impl Write) -> io::Result<Verdict> {
        let Judged { failures, findings, families, smelled, spent, .. } = self;
        let listed = |family: &Family| Json::Compact.written(family).map_err(io::Error::other);
        families.listed().iter().map(|family| writeln!(out, "{}", listed(family)?)).find(Result::is_err).transpose()?;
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
            Shown::Gate | Shown::Smells(_) | Shown::Families => Ok(decided),
        }
    }
}

impl From<Verdict> for ExitCode {
    fn from(verdict: Verdict) -> ExitCode {
        match verdict {
            Verdict::Clean => ExitCode::SUCCESS,
            Verdict::Violations | Verdict::Refused => ExitCode::FAILURE,
        }
    }
}
