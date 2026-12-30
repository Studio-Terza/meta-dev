use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use json_derive::Ours;
use json_ports::Json;
use newtype::Count;
use pipeline::Measure;

use crate::kills::log::Test;
use crate::kills::outcomes::Mutant;

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct Matrix {
        kills: BTreeMap<Test, BTreeSet<Mutant>>,
        caught: BTreeSet<Mutant>,
        missed: BTreeSet<Mutant>,
        unviable: BTreeSet<Mutant>,
        golden: BTreeSet<Test>,
    }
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

impl Matrix {
    pub(crate) fn seen(tests: BTreeSet<Test>) -> Matrix {
        Matrix { kills: tests.into_iter().map(|test| (test, BTreeSet::new())).collect(), ..Matrix::default() }
    }

    pub(crate) fn caught(mutant: &Mutant, failed: BTreeSet<Test>, golden: BTreeSet<Test>) -> Matrix {
        let kills = failed.into_iter().map(|test| (test, BTreeSet::from([mutant.clone()]))).collect();
        Matrix { kills, caught: BTreeSet::from([mutant.clone()]), golden, ..Matrix::default() }
    }

    pub(crate) fn missed(mutant: Mutant) -> Matrix {
        Matrix { missed: BTreeSet::from([mutant]), ..Matrix::default() }
    }

    pub(crate) fn unviable(mutant: Mutant) -> Matrix {
        Matrix { unviable: BTreeSet::from([mutant]), ..Matrix::default() }
    }
}

impl From<Matrix> for Report {
    fn from(matrix: Matrix) -> Report {
        let kills = &matrix.kills;
        let attributed: BTreeSet<&Mutant> = kills.values().flatten().collect();
        let golden = kills.iter().filter(|(test, _)| matrix.golden.contains(*test));
        let noticed: BTreeSet<Mutant> = golden.clone().flat_map(|(_, killed)| killed).cloned().collect();
        let killing = kills.iter().filter(|(_, killed)| killed.first().is_some());
        let twins = BTreeMap::total(
            killing.clone().map(|(test, killed)| BTreeMap::from([(killed.clone(), vec![test.clone()])])),
        );
        Report {
            caught: Count::of(&matrix.caught),
            unviable: Count::of(&matrix.unviable),
            missed: matrix.missed.iter().cloned().collect(),
            unattributed: matrix.caught.iter().filter(|mutant| !attributed.contains(mutant)).cloned().collect(),
            golden: golden.map(|(test, _)| test.clone()).collect(),
            tautological: kills.iter().filter(|(_, killed)| killed.is_empty()).map(|(test, _)| test.clone()).collect(),
            redundant: twins.into_values().filter(|tests| tests.len() > 1).collect(),
            pinning: killing
                .filter(|(test, killed)| !matrix.golden.contains(*test) && killed.is_disjoint(&noticed))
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
