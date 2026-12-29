use std::collections::BTreeSet;
use std::fmt;

use json_derive::Ours;
use json_ports::Json;
use newtype_derive::{Newtype, Serialize};
use pipeline::{Edges, Measure};

use crate::kills::log::Test;
use crate::kills::outcomes::Mutant;

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct Matrix {
        kills: Edges<Test, Mutant>,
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

#[derive(Newtype, Serialize, Clone, Copy, Debug)]
struct Count(usize);

#[derive(Ours, Debug, serde::Serialize)]
struct Row {
    test: Test,
    killed: Vec<Mutant>,
}

impl Matrix {
    pub(crate) fn seen(tests: BTreeSet<Test>) -> Matrix {
        Matrix { kills: Edges::total(tests.into_iter().map(Edges::node)), ..Matrix::default() }
    }

    pub(crate) fn caught(mutant: &Mutant, failed: BTreeSet<Test>, golden: BTreeSet<Test>) -> Matrix {
        let kills = Edges::total(failed.into_iter().map(|test| Edges::edge(test, mutant.clone())));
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
        let attributed = kills.reached();
        let golden: Vec<&Test> = kills.nodes().filter(|test| matrix.golden.contains(*test)).collect();
        let noticed: BTreeSet<Mutant> =
            golden.iter().filter_map(|test| kills.targets(test)).flatten().cloned().collect();
        let killed = |test: &Test| kills.targets(test).cloned().unwrap_or_default();
        let twins = kills.neighbourhoods().crowded();
        Report {
            caught: Count(matrix.caught.len()),
            unviable: Count(matrix.unviable.len()),
            missed: matrix.missed.iter().cloned().collect(),
            unattributed: matrix.caught.iter().filter(|mutant| !attributed.contains(mutant)).cloned().collect(),
            golden: golden.into_iter().cloned().collect(),
            tautological: kills.nodes().filter(|test| killed(test).is_empty()).cloned().collect(),
            redundant: twins
                .nodes()
                .filter(|shared| !shared.is_empty())
                .filter_map(|shared| twins.targets(shared))
                .map(|tests| tests.iter().cloned().collect())
                .collect(),
            pinning: kills
                .nodes()
                .filter(|test| !matrix.golden.contains(*test))
                .filter(|test| killed(test).first().is_some() && killed(test).is_disjoint(&noticed))
                .cloned()
                .collect(),
            kills: kills
                .nodes()
                .map(|test| Row { test: test.clone(), killed: killed(test).into_iter().collect() })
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
            unattributed: Count(self.unattributed.len()),
            missed: Count(self.missed.len()),
            unviable: self.unviable,
            tests: Count(self.kills.len()),
            golden: Count(self.golden.len()),
            tautological: Count(self.tautological.len()),
            redundant: Count(self.redundant.iter().map(Vec::len).sum()),
            groups: Count(self.redundant.len()),
            pinning: Count(self.pinning.len()),
        }
    }
}
