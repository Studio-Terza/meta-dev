use std::str::FromStr;

use file_ports::Location;
use json_derive::Foreign;
use json_ports::{Format, Json, JsonFailure};
use machine::FileOf;
use newtype_derive::{Deserialize, Display, Serialize};

use crate::kills::log::Log;
use crate::kills::report::Run;

#[derive(Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Mutant(String);

#[derive(Debug)]
pub(crate) struct Ran {
    scenario: Scenario,
    summary: Summary,
    log: Log,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Fate {
    Inventory,
    Caught,
    Missed,
    Unviable,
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

impl FromStr for Outcomes {
    type Err = JsonFailure;

    fn from_str(text: &str) -> Result<Outcomes, JsonFailure> {
        Json::read(text)
    }
}

impl FromIterator<Outcomes> for Outcomes {
    fn from_iter<Listed: IntoIterator<Item = Outcomes>>(listed: Listed) -> Outcomes {
        Outcomes { outcomes: listed.into_iter().flat_map(|one| one.outcomes).collect() }
    }
}

impl Outcomes {
    const LISTING: &'static str = "outcomes.json";

    pub(crate) fn within(directory: &Location) -> FileOf<Outcomes> {
        FileOf::from(directory.join(Outcomes::LISTING))
    }

    pub(crate) fn under(self, directory: &Location) -> Outcomes {
        let placed =
            |Outcome { scenario, summary, log_path }| Outcome { scenario, summary, log_path: directory.join(log_path) };
        Outcomes { outcomes: self.outcomes.into_iter().map(placed).collect() }
    }

    pub(crate) fn logs(&self) -> Vec<FileOf<Log>> {
        self.outcomes.iter().map(|outcome| FileOf::from(outcome.log_path.clone())).collect()
    }

    pub(crate) fn ran(self, logs: Vec<Log>) -> Vec<Ran> {
        let told = self.outcomes.into_iter().zip(logs);
        told.map(|(Outcome { scenario, summary, .. }, log)| Ran { scenario, summary, log }).collect()
    }
}

impl Ran {
    pub(crate) fn run(self) -> Run {
        let fate = match self.summary {
            Summary::CaughtMutant | Summary::Timeout => Fate::Caught,
            Summary::MissedMutant => Fate::Missed,
            Summary::Unviable => Fate::Unviable,
            Summary::Success | Summary::Failure => Fate::Inventory,
        };
        let mutant = match self.scenario {
            Scenario::Baseline => None,
            Scenario::Mutant(Named { name }) => Some(name),
        };
        self.log.run(fate, mutant)
    }
}
