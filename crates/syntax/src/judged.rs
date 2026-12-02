use std::collections::BTreeSet;
use std::io::{self, Write};
use std::mem;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use file_ports::Files;
use pipeline::Measure;

use crate::budget::Budget;
use crate::failure::Failure;
use crate::finding::Findings;
use crate::lints::QueryFacts;
use crate::pool::Pool;
use crate::reading::{Read, Reader};
use crate::spent::{Spent, Stage};
use crate::tree::Tree;
use crate::walk::Walker;
use crate::workspace::Workspace;

pipeline::measured! {
    #[derive(Debug)]
    pub struct Judged {
        failures: Vec<Failure>,
        findings: Findings,
        budget: Budget,
        queries: QueryFacts,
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
}

impl Judged {
    pub fn read(files: &(impl Files + Sync), working: &Path, roots: &[PathBuf]) -> Judged {
        let run = || {
            let mut judged = Judged::default();
            let whole = judged
                .spent
                .timed(Stage::Run, || Judged::total(roots.iter().map(|root| Judged::tree(files, working, root))));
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

    fn tree(files: &(impl Files + Sync), working: &Path, root: &Path) -> Judged {
        let mut spent = Spent::default();
        let found = spent.timed(Stage::Find, || {
            Tree::read(files, working, root).and_then(|tree| Workspace::found(&tree).map(|workspace| (tree, workspace)))
        });
        match found {
            Ok((tree, workspace)) => {
                let packages = workspace.packages().to_vec();
                let Read { failures, mut facts, spent: reading } = Reader::new(&tree).read(workspace.into_roots());
                let budget = facts.test_budget;
                let queries = mem::take(&mut facts.store_queries);
                let findings = spent.timed(Stage::Reduce, || Findings::from(facts.findings(&packages)));
                Judged { failures, findings, budget, queries, spent: spent.joined(reading) }
            }
            Err(failure) => Judged { spent, ..Judged::failed(failure) },
        }
    }

    #[must_use]
    pub fn queries(&self) -> &BTreeSet<String> {
        self.queries.queries()
    }

    fn decided(&self) -> Verdict {
        let failed = self.failures.first().map(|_| Verdict::Refused);
        let violated = self.findings.first().map(|_| ()).or(self.budget.exceeded().map(|_| ()));
        failed.or(violated.map(|()| Verdict::Violations)).unwrap_or(Verdict::Clean)
    }

    pub fn written(self, shown: Shown, out: &mut impl Write, err: &mut impl Write) -> io::Result<Verdict> {
        let decided = self.decided();
        let Judged { failures, findings, budget, spent, .. } = self;
        let mut said: Vec<String> = failures.iter().map(ToString::to_string).collect();
        said.sort();
        said.iter().try_for_each(|failure| writeln!(err, "{failure}"))?;
        findings.written(&Walker::headlines(), err)?;
        budget.exceeded().map_or_else(|| writeln!(out, "{budget}"), |exceeded| writeln!(err, "{exceeded}"))?;
        match shown {
            Shown::Timings => spent.written(out).map(|_| decided),
            Shown::Gate => Ok(decided),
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
