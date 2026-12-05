use file_ports::Text;
use gh_ports::Repository;
use invariants::Ignoring;
use machine::Refusal;
use toml_ports::{Toml, TomlFailure};
use transcript_ports::SessionId;

use super::ignored::Ignored;
use super::place::{Given, Place};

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
    pub fn heard(read: Result<Text, Refusal>) -> Local {
        let text = read.ignoring(Ignored::Unconfigured);
        text.and_then(|written| Local::read(&written).ignoring(Ignored::Unconfigured)).unwrap_or_default()
    }

    pub fn read(text: &Text) -> Result<Local, TomlFailure> {
        Toml::read(text.read())
    }

    pub fn origin(&self, resolved: impl Fn(&Given) -> Place) -> Option<Origin> {
        let repository = self.repository.clone()?;
        self.checkout.as_ref().map(|checkout| Origin { checkout: resolved(checkout), repository })
    }
}
