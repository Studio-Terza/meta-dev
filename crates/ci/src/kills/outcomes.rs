use cargo_ports::Placed;
use file_ports::{Location, Text};
use json_ports::Json;
use newtype_derive::{Deserialize, Display, Newtype, Serialize};

use crate::failure::Failure;
use crate::kills::log::Log;
use crate::named::File;

#[derive(Newtype, Deserialize, Display, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Mutant(Text);

#[derive(Debug)]
pub(crate) struct Ran {
    pub fate: Fate,
    pub log: Log,
}

#[derive(Debug)]
pub(crate) enum Fate {
    Inventory,
    Caught(Mutant),
    Missed(Mutant),
    Unviable(Mutant),
}

#[derive(Debug, serde::Deserialize)]
struct Outcomes {
    outcomes: Vec<Outcome>,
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

impl Outcome {
    pub(crate) fn listing(directory: &File) -> File {
        directory.holding(Placed::Outcomes)
    }

    pub(crate) fn logged(&self, directory: &File) -> File {
        directory.holding(self.log_path.clone())
    }

    pub(crate) fn all(path: File, text: &Text) -> Result<Vec<Outcome>, Failure> {
        let outcomes: Outcomes = Json::read(text).map_err(|source| Failure::Outcomes { path, source })?;
        Ok(outcomes.outcomes)
    }

    pub(crate) fn ran(self, text: &Text) -> Ran {
        let fate = match self.scenario {
            Scenario::Baseline => Fate::Inventory,
            Scenario::Mutant(Named { name }) => match self.summary {
                Summary::CaughtMutant | Summary::Timeout => Fate::Caught(name),
                Summary::MissedMutant => Fate::Missed(name),
                Summary::Unviable => Fate::Unviable(name),
                Summary::Success | Summary::Failure => Fate::Inventory,
            },
        };
        Ran { fate, log: Log::read(text) }
    }
}
