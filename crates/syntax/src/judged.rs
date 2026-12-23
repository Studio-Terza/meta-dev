use std::collections::BTreeSet;

use console_ports::Told;
use file_ports::{Location, Text};
use json_ports::{Json, JsonFailure};
use pipeline::Measure;

use crate::audit::Audit;
use crate::failure::Failure;
use crate::families::Families;
use crate::finding::Findings;
use crate::lints::QueryFacts;
use crate::pool::Pool;
use crate::reading::{Read, Reader};
use crate::smells::{Half, Smelled, Smells};
use crate::spent::{Spent, Stage, Timing};
use crate::tree::{Holding, Rooted, Tree};
use crate::walk::Facts;
use crate::workspace::Workspace;

#[derive(newtype_derive::Measure, Debug, Default)]
pub struct Judged {
    failures: Vec<Failure>,
    findings: Findings,
    queries: QueryFacts,
    families: Families,
    smelled: Vec<Smelled>,
    spent: Spent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shown {
    Gate,
    Timings,
    Smells(Half),
    Families,
}

#[derive(Clone, Copy, Debug)]
struct Judging<'held> {
    holding: &'held Holding,
    working: &'held Location,
    shown: Shown,
}

impl Judged {
    #[must_use]
    pub fn read(holding: &Holding, working: &Location, roots: &[Location], shown: Shown) -> Judged {
        let judging = Judging { holding, working, shown };
        let run = || {
            let mut judged = Judged::default();
            let whole = judged.spent.timed(Stage::Run, || Judged::total(roots.iter().map(|root| judging.judged(root))));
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
}

impl Judging<'_> {
    fn judged(self, root: &Location) -> Judged {
        let Judging { holding, working, shown } = self;
        let mut spent = Spent::default();
        let found = spent.timed(Stage::Find, || {
            Tree::of(holding, working, root).and_then(|tree| Workspace::found(&tree).map(|workspace| (tree, workspace)))
        });
        match found {
            Ok((tree, Workspace { packages, roots })) => {
                let Read { failures: unparsed, mut facts, spent: reading } = Reader::new(&tree).read(roots);
                let queries = facts.store_queries.asked();
                let resolved = facts.resolved(&mut spent);
                let families = match shown {
                    Shown::Families => Families::of(&resolved.graph),
                    Shown::Gate | Shown::Timings | Shown::Smells(_) => Families::default(),
                };
                let judged = spent.timed(Stage::Judge, || Facts::judged(&resolved, &packages));
                let held = spent.timed(Stage::Reduce, || facts.findings(&packages));
                let findings: Findings = judged.into_iter().chain(held).collect();
                let asked = match shown {
                    Shown::Smells(half) => Some(half),
                    Shown::Gate | Shown::Timings | Shown::Families => None,
                };
                let (smelled, unread) =
                    match asked.map(|half| tree.rooted(holding, Rooted::Smells).map(|smells| (half, smells))) {
                        Some(Ok((half, smells))) => (Smells::judged(smells, half, &tree, &findings), None),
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
}

impl Judged {
    #[must_use]
    pub fn queries(&self) -> &BTreeSet<Text> {
        &self.queries.queries
    }

    pub fn made<Held>(self, built: impl FnOnce(Families) -> Held) -> Held {
        built(self.families)
    }

    pub fn told(self, shown: Shown) -> Result<Told, JsonFailure> {
        let Judged { failures, findings, families, smelled, spent, .. } = self;
        let timings: Vec<Timing> = match shown {
            Shown::Timings => spent.timings().collect(),
            Shown::Gate | Shown::Smells(_) | Shown::Families => Vec::new(),
        };
        let listed = families.listed().iter().map(|family| Json::Compact.written(family));
        let smells = smelled.iter().map(|smell| Json::Compact.written(smell));
        let timed = timings.iter().map(|timing| Json::Compact.written(timing));
        let mut failed: Vec<Text> = failures.iter().map(Text::told).collect();
        failed.sort();
        Ok(Told {
            shown: listed.chain(smells).chain(timed).collect::<Result<Vec<Text>, JsonFailure>>()?,
            complaints: failed.into_iter().chain(findings.lines()).collect(),
        })
    }
}
