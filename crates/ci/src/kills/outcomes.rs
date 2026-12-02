use std::path::{Path, PathBuf};

use json_ports::Json;
use newtype::{Deserialize, Newtype, Serialize};

use crate::failure::Failure;
use crate::kills::log::Log;

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Mutant(String);

#[derive(Debug)]
pub(crate) struct Shard;

impl AsRef<str> for Mutant {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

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

#[derive(Debug, serde::Deserialize)]
struct Outcomes {
    outcomes: Vec<Outcome>,
}

#[derive(Clone, Debug, serde::Deserialize)]
pub(crate) struct Outcome {
    scenario: Scenario,
    summary: Summary,
    log_path: PathBuf,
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

impl Shard {
    const OUTCOMES: &'static str = "outcomes.json";

    pub(crate) fn listing(directory: &Path) -> PathBuf {
        directory.join(Shard::OUTCOMES)
    }

    pub(crate) fn outcomes(path: PathBuf, text: &str) -> Result<Vec<Outcome>, Failure> {
        let outcomes: Outcomes = Json::read(text).map_err(|source| Failure::Outcomes { path, source })?;
        Ok(outcomes.outcomes)
    }
}

impl Outcome {
    pub(crate) fn log(&self, directory: &Path) -> PathBuf {
        directory.join(&self.log_path)
    }

    pub(crate) fn ran(self, text: &str) -> Ran {
        Ran { scenario: self.scenario, summary: self.summary, log: Log::read(text) }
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
