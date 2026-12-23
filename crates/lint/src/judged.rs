use std::collections::BTreeSet;

use console_ports::Told;
use detectors::{Audit, Families, Half, Smelled, Smells};
use file_ports::{Location, Text};
use graph::{Program, Queries};
use json_ports::{Json, JsonFailure};
use lints::{Findings, Judge};
use pipeline::Measure;
use syntax::{Read, Reader};
use thread_ports::Threads;
use workspace::{Holding, Rooted, Tree, Workspace};

use crate::failure::Failure;
use crate::spent::{Spent, Stage, Timing};

#[derive(newtype_derive::Measure, Debug, Default)]
pub struct Judged {
    failures: Vec<Failure>,
    findings: Findings,
    queries: Queries,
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
        match Threads::installed(run) {
            Ok(judged) => judged,
            Err(unthreaded) => Judged::failed(unthreaded.into()),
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
                let Read { failures: unparsed, heard, unreached } =
                    spent.timed(Stage::Read, || Reader::new(&tree).read(roots));
                let program = spent.timed(Stage::Resolve, || Program::of(heard, unreached));
                let families = match shown {
                    Shown::Families => Families::of(&program.graph),
                    Shown::Gate | Shown::Timings | Shown::Smells(_) => Families::default(),
                };
                let queries = program.graph.queries();
                let findings = spent.timed(Stage::Judge, || Judge::found(&program, &packages));
                let asked = match shown {
                    Shown::Smells(half) => Some(half),
                    Shown::Gate | Shown::Timings | Shown::Families => None,
                };
                let (smelled, unread) =
                    match asked.map(|half| tree.rooted(holding, Rooted::Smells).map(|smells| (half, smells))) {
                        Some(Ok((half, smells))) => (Smells::judged(smells, half, &tree, &program, &findings), None),
                        Some(Err(failure)) => (Vec::new(), Some(Failure::from(failure))),
                        None => (Vec::new(), None),
                    };
                let audited = match tree.rooted::<Audit>(holding, Rooted::Audit) {
                    Ok(audit) => audit.unsettled(&tree, &program).into_iter().map(Failure::from).collect(),
                    Err(failure) => vec![failure.into()],
                };
                let failures = unparsed.into_iter().map(Failure::from).chain(unread).chain(audited).collect();
                Judged { failures, findings, queries, families, smelled, spent }
            }
            Err(failure) => Judged { spent, ..Judged::failed(failure.into()) },
        }
    }
}

impl Judged {
    #[must_use]
    pub fn queries(&self) -> &BTreeSet<Text> {
        &self.queries.0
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
