use std::collections::BTreeSet;

use grammar::test_log::Verdict;
use json_derive::Ours;
use number_ports::Count;
use pipeline::{Edges, Measure};

use crate::kills::log::Test;
use crate::kills::outcomes::{Fate, Mutant, Ran};

#[derive(newtype_derive::Measure, Debug, Default)]
pub(crate) struct Matrix {
    kills: Edges<Test, Mutant>,
    caught: BTreeSet<Mutant>,
    missed: BTreeSet<Mutant>,
    unviable: BTreeSet<Mutant>,
    golden: BTreeSet<Test>,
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

impl From<Ran> for Matrix {
    fn from(Ran { fate, log }: Ran) -> Matrix {
        let seen = Edges::total(log.runs.iter().map(|run| Edges::node(run.test.clone())));
        match fate {
            Fate::Inventory => Matrix { kills: seen, ..Matrix::default() },
            Fate::Caught(mutant) => {
                let failed = log.runs.iter().filter(|run| run.verdict == Verdict::Failed);
                let killed = failed.map(|run| Edges::edge(run.test.clone(), mutant.clone()));
                let kills = seen.joined(Edges::total(killed));
                Matrix { kills, caught: BTreeSet::from([mutant]), golden: log.differed, ..Matrix::default() }
            }
            Fate::Missed(mutant) => Matrix { kills: seen, missed: BTreeSet::from([mutant]), ..Matrix::default() },
            Fate::Unviable(mutant) => Matrix { kills: seen, unviable: BTreeSet::from([mutant]), ..Matrix::default() },
        }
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
            caught: Count::of(&matrix.caught),
            unviable: Count::of(&matrix.unviable),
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
