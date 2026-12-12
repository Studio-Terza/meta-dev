use file_ports::Text;
use gh_ports::Repository;
use machine::Refusal;
use toml_ports::{Toml, TomlFailure};
use transcript_ports::SessionId;

use super::place::{Given, Place};
use crate::cli::failure::Failure;

#[derive(Debug, Default, serde::Deserialize)]
pub struct Local {
    pub checkout: Option<Given>,
    pub repository: Option<Repository>,
    pub queue: Option<Given>,
    pub specs: Option<Given>,
    pub work: Option<Worker>,
}

#[derive(Debug, serde::Deserialize)]
pub struct Worker {
    pub session: SessionId,
    pub transcript: Given,
    pub brief: Given,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    pub checkout: Place,
    pub repository: Repository,
}

impl Local {
    pub fn heard(read: Result<Text, Refusal>) -> Result<Local, Failure> {
        match read {
            Ok(written) => Local::read(&written).map_err(Failure::Unconfigured),
            Err(Refusal::Missing) => Ok(Local::default()),
            Err(refused) => Err(Failure::Unlocated(refused)),
        }
    }

    pub fn read(text: &Text) -> Result<Local, TomlFailure> {
        Toml::read(text.read())
    }

    pub fn origin(&self, resolved: impl Fn(&Given) -> Place) -> Option<Origin> {
        let repository = self.repository.clone()?;
        self.checkout.as_ref().map(|checkout| Origin { checkout: resolved(checkout), repository })
    }
}
