use file_ports::Location;
use grammar::Grammar;
use json_derive::Foreign;
use json_ports::{Json, JsonFailure};
use machine::{File, FileOf};
use newtype::{Newtype, Wrapping};
use newtype_derive::{Deserialize, Newtype, Serialize};

use crate::kills::log::Log;

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Mutant(String);

#[derive(Debug)]
pub(crate) struct Ran {
    scenario: Scenario,
    summary: Summary,
    log: Log,
}

#[derive(Debug)]
pub(crate) enum Fate<'outcome> {
    Inventory,
    Caught(&'outcome Mutant),
    Missed(&'outcome Mutant),
    Unviable(&'outcome Mutant),
}

#[derive(Foreign, Debug, serde::Deserialize)]
pub(crate) struct Outcomes {
    pub outcomes: Vec<Outcome>,
}

#[derive(Clone, Debug, serde::Deserialize)]
pub(crate) struct Outcome {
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
}

impl Outcome {
    pub(crate) fn log(&self, directory: &File) -> FileOf<Log> {
        FileOf::from(File::new(directory.inner().join(&self.log_path)))
    }

    pub(crate) fn ran(self, log: Log) -> Ran {
        Ran { scenario: self.scenario, summary: self.summary, log }
    }
}

impl Ran {
    pub(crate) fn log(&self) -> &Log {
        &self.log
    }

    pub(crate) fn fate(&self) -> Fate<'_> {
        match &self.scenario {
            Scenario::Baseline => Fate::Inventory,
            Scenario::Mutant(Named { name }) => match self.summary {
                Summary::CaughtMutant | Summary::Timeout => Fate::Caught(name),
                Summary::MissedMutant => Fate::Missed(name),
                Summary::Unviable => Fate::Unviable(name),
                Summary::Success | Summary::Failure => Fate::Inventory,
            },
        }
    }
}
