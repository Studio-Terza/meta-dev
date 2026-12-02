use std::collections::BTreeSet;
use std::fmt;

use derive::Ours;
use grammar::test_log::Verdict;
use newtype::{Display, Newtype, Serialize};
use pipeline::{Edges, Measure};

use crate::kills::log::Test;
use crate::kills::outcomes::{Fate, Mutant, Ran};

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct Matrix {
        kills: Edges<Test, Mutant>,
        caught: BTreeSet<Mutant>,
        missed: BTreeSet<Mutant>,
        unviable: BTreeSet<Mutant>,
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

#[derive(Newtype, Display, Serialize, Clone, Copy, Debug)]
struct Count(usize);

#[derive(Ours, Debug, serde::Serialize, serde::Deserialize)]
pub(crate) struct Row {
    test: Test,
    killed: Vec<Mutant>,
}

#[derive(Debug, Default, serde::Deserialize)]
pub(crate) struct Reach {
    #[serde(default)]
    kills: Vec<Row>,
}

impl Matrix {
    pub(crate) fn of(ran: &Ran) -> Matrix {
        let seen = Edges::total(ran.log().runs.iter().map(|run| Edges::node(run.test.clone())));
        let fated = |mutant: &Mutant| BTreeSet::from([mutant.clone()]);
        match ran.fate() {
            Fate::Inventory => Matrix { kills: seen, ..Matrix::default() },
            Fate::Caught(mutant) => {
                let failed = ran.log().runs.iter().filter(|run| run.verdict == Verdict::Failed);
                let killed = failed.map(|run| Edges::edge(run.test.clone(), mutant.clone()));
                Matrix { kills: seen.joined(Edges::total(killed)), caught: fated(mutant), ..Matrix::default() }
            }
            Fate::Missed(mutant) => Matrix { kills: seen, missed: fated(mutant), ..Matrix::default() },
            Fate::Unviable(mutant) => Matrix { kills: seen, unviable: fated(mutant), ..Matrix::default() },
        }
    }
}

impl Report {
    pub(crate) fn judged(matrix: &Matrix, goldens: &BTreeSet<Test>) -> Report {
        let kills = &matrix.kills;
        let attributed = kills.reached();
        let golden: Vec<&Test> = kills.nodes().filter(|test| goldens.contains(test)).collect();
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
                .filter(|test| !goldens.contains(test))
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

impl Reach {
    pub(crate) fn rows(&self) -> impl Iterator<Item = &Row> {
        self.kills.iter()
    }
}

impl Row {
    pub(crate) fn test(&self) -> &Test {
        &self.test
    }

    pub(crate) fn killed(&self) -> &[Mutant] {
        &self.killed
    }
}

impl fmt::Display for Report {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "kill matrix: {} mutants caught, {} by no named test, {} missed, {} unviable; {} tests, {} golden: {} tautological, {} in {} redundant groups, {} pinning",
            self.caught,
            self.unattributed.len(),
            self.missed.len(),
            self.unviable,
            self.kills.len(),
            self.golden.len(),
            self.tautological.len(),
            self.redundant.iter().map(Vec::len).sum::<usize>(),
            self.redundant.len(),
            self.pinning.len(),
        )
    }
}
