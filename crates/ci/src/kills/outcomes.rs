use file_ports::Location;
use grammar::Grammar;
use json_derive::Foreign;
use json_ports::{Json, JsonFailure};
use machine::{File, FileOf};
use newtype::{Newtype, Wrapping};
use newtype_derive::{Deserialize, Newtype, Serialize};

use crate::kills::log::Log;
use crate::kills::report::Matrix;

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Mutant(String);

#[derive(Debug)]
pub(crate) struct Ran {
    scenario: Scenario,
    summary: Summary,
    log: Log,
}

#[derive(Debug)]
pub(crate) enum Fate {
    Inventory,
    Caught(Mutant),
    Missed(Mutant),
    Unviable(Mutant),
}

#[derive(Foreign, Debug, serde::Deserialize)]
pub(crate) struct Outcomes {
    outcomes: Vec<Outcome>,
}

#[derive(Clone, Debug, serde::Deserialize)]
struct Outcome {
    scenario: Scenario,
    summary: Summary,
    log_path: Location,
}

#[derive(Clone, Debug, serde::Deserialize)]
enum Scenario {
    Baseline,
    Mutant(Named),
}

#[derive(Clone, Debug, serde::Deserialize)]
struct Named {
    name: Mutant,
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
enum Summary {
    Success,
    CaughtMutant,
    MissedMutant,
    Unviable,
    Failure,
    Timeout,
}

impl Grammar for Outcomes {
    type Unread = JsonFailure;

    fn parsed(text: &str) -> Result<Outcomes, JsonFailure> {
        Json::read(text)
    }
}

impl Outcomes {
    const LISTING: &'static str = "outcomes.json";

    pub(crate) fn within(directory: &File) -> FileOf<Outcomes> {
        FileOf::from(File::new(directory.inner().join(Outcomes::LISTING)))
    }

    pub(crate) fn logs(&self, directory: &File) -> Vec<FileOf<Log>> {
        let paths = self.outcomes.iter().map(|outcome| directory.inner().join(&outcome.log_path));
        paths.map(|path| FileOf::from(File::new(path))).collect()
    }

    pub(crate) fn ran(self, logs: Vec<Log>) -> Vec<Ran> {
        let told = self.outcomes.into_iter().zip(logs);
        told.map(|(Outcome { scenario, summary, .. }, log)| Ran { scenario, summary, log }).collect()
    }
}

impl Ran {
    pub(crate) fn matrix(self) -> Matrix {
        let Ran { scenario, summary, log } = self;
        log.matrix(match scenario {
            Scenario::Baseline => Fate::Inventory,
            Scenario::Mutant(Named { name }) => match summary {
                Summary::CaughtMutant | Summary::Timeout => Fate::Caught(name),
                Summary::MissedMutant => Fate::Missed(name),
                Summary::Unviable => Fate::Unviable(name),
                Summary::Success | Summary::Failure => Fate::Inventory,
            },
        })
    }
}
