use std::collections::BTreeSet;
use std::fmt;

use json_derive::Ours;
use json_ports::Json;
use newtype_derive::{Newtype, Serialize};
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
    pub(crate) fn of(ran: &Ran) -> Matrix {
        let seen = Edges::total(ran.log().ran.iter().map(|test| Edges::node(test.clone())));
        let fated = |mutant: &Mutant| BTreeSet::from([mutant.clone()]);
        match ran.fate() {
            Fate::Inventory => Matrix { kills: seen, ..Matrix::default() },
            Fate::Caught(mutant) => {
                let killed = ran.log().failed.iter().map(|test| Edges::edge(test.clone(), mutant.clone()));
                let golden = ran.log().differed.clone();
                Matrix { kills: seen.joined(Edges::total(killed)), caught: fated(mutant), golden, ..Matrix::default() }
            }
            Fate::Missed(mutant) => Matrix { kills: seen, missed: fated(mutant), ..Matrix::default() },
            Fate::Unviable(mutant) => Matrix { kills: seen, unviable: fated(mutant), ..Matrix::default() },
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
