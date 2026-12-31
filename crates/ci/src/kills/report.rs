use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use json_derive::Ours;
use json_ports::Json;
use newtype::Count;
use pipeline::Measure;

use crate::kills::log::Test;
use crate::kills::outcomes::{Fate, Mutant};

#[derive(Debug)]
pub(crate) struct Run {
    fate: Fate,
    mutant: Option<Mutant>,
    ran: BTreeSet<Test>,
    failed: BTreeSet<Test>,
    differed: BTreeSet<Test>,
}

#[derive(Ours, Debug, serde::Serialize)]
pub(crate) struct Report {
    caught: Count,
    unviable: Count,
    missed: Vec<Mutant>,
    unattributed: Vec<Mutant>,
    golden: Vec<Test>,
    tautological: Vec<Test>,
    redundant: Vec<Vec<Test>>,
    pinning: Vec<Test>,
    kills: Vec<Row>,
}

#[derive(Ours, Debug, serde::Serialize)]
pub(crate) struct Summary {
    caught: Count,
    unattributed: Count,
    missed: Count,
    unviable: Count,
    tests: Count,
    golden: Count,
    tautological: Count,
    redundant: Count,
    groups: Count,
    pinning: Count,
}

#[derive(Ours, Debug, serde::Serialize)]
struct Row {
    test: Test,
    killed: Vec<Mutant>,
}

impl Run {
    pub(crate) fn new(
        fate: Fate,
        mutant: Option<Mutant>,
        ran: BTreeSet<Test>,
        failed: BTreeSet<Test>,
        differed: BTreeSet<Test>,
    ) -> Run {
        Run { fate, mutant, ran, failed, differed }
    }
}

impl From<Vec<Run>> for Report {
    fn from(runs: Vec<Run>) -> Report {
        let ended = |fate: Fate| runs.iter().filter(move |run| run.fate == fate);
        let [caught, missed, unviable] = [Fate::Caught, Fate::Missed, Fate::Unviable]
            .map(|fate| ended(fate).filter_map(|run| run.mutant.clone()).collect::<BTreeSet<Mutant>>());
        let differed: BTreeSet<&Test> = ended(Fate::Caught).flat_map(|run| &run.differed).collect();
        let seen = runs.iter().flat_map(|run| &run.ran).map(|test| (test.clone(), BTreeSet::new()));
        let failed = ended(Fate::Caught).flat_map(|run| {
            run.failed.iter().map(|test| (test.clone(), run.mutant.iter().cloned().collect::<BTreeSet<Mutant>>()))
        });
        let kills = &BTreeMap::total(seen.chain(failed).map(|killed| BTreeMap::from([killed])));
        let attributed: BTreeSet<&Mutant> = kills.values().flatten().collect();
        let golden = kills.iter().filter(|(test, _)| differed.contains(test));
        let noticed: BTreeSet<Mutant> = golden.clone().flat_map(|(_, killed)| killed).cloned().collect();
        let killing = kills.iter().filter(|(_, killed)| killed.first().is_some());
        let twins = BTreeMap::total(
            killing.clone().map(|(test, killed)| BTreeMap::from([(killed.clone(), vec![test.clone()])])),
        );
        Report {
            caught: Count::of(&caught),
            unviable: Count::of(unviable),
            missed: missed.into_iter().collect(),
            unattributed: caught.iter().filter(|mutant| !attributed.contains(mutant)).cloned().collect(),
            golden: golden.map(|(test, _)| test.clone()).collect(),
            tautological: kills.iter().filter(|(_, killed)| killed.is_empty()).map(|(test, _)| test.clone()).collect(),
            redundant: twins.into_values().filter(|tests| tests.len() > 1).collect(),
            pinning: killing
                .filter(|(test, killed)| !differed.contains(test) && killed.is_disjoint(&noticed))
                .map(|(test, _)| test.clone())
                .collect(),
            kills: kills
                .iter()
                .map(|(test, killed)| Row { test: test.clone(), killed: killed.iter().cloned().collect() })
                .collect(),
        }
    }
}

impl fmt::Display for Report {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "{}", Json::Pretty.written(self).map_err(|_unwritten| fmt::Error)?)
    }
}

impl Report {
    pub(crate) fn summary(&self) -> Summary {
        Summary {
            caught: self.caught,
            unattributed: Count::of(&self.unattributed),
            missed: Count::of(&self.missed),
            unviable: self.unviable,
            tests: Count::of(&self.kills),
            golden: Count::of(&self.golden),
            tautological: Count::of(&self.tautological),
            redundant: Count::of(self.redundant.iter().flatten()),
            groups: Count::of(&self.redundant),
            pinning: Count::of(&self.pinning),
        }
    }
}
