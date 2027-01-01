use design_ports::Agent;
use file_ports::{Location, Text};
use git_ports::Repository;
use invariants::Ignoring;
use machine::{Answerer, Read, Refusal, Request};
use toml_ports::Toml;

use super::ignored::Ignored;

#[derive(json_derive::Foreign, Debug, Default, serde::Deserialize)]
struct Configured {
    checkout: Option<Location>,
    repository: Option<Repository>,
}

#[derive(Debug)]
pub struct Local {
    home: Location,
    configured: Configured,
}

#[derive(Debug)]
pub struct Locals {
    home: Location,
    read: Read,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    checkout: Location,
    repository: Repository,
}

impl Locals {
    pub fn new(file: Location, home: Location) -> Locals {
        Locals { home, read: Read::new(file) }
    }

    pub fn local(&self, read: Result<Text, Refusal>) -> Local {
        let text = read.ignoring(Ignored::Unconfigured);
        let configured = text.and_then(|written| written.decoded::<Toml, Configured>().ignoring(Ignored::Unconfigured));
        Local { home: self.home.clone(), configured: configured.unwrap_or_default() }
    }
}

impl Request for Locals {
    type Answer = Local;

    fn answer(&self, answers: &impl Answerer) -> Local {
        self.local(self.read.answer(answers))
    }
}

impl Local {
    pub fn origin(&self) -> Option<Origin> {
        let repository = self.configured.repository.clone()?;
        self.configured
            .checkout
            .as_ref()
            .map(|checkout| Origin { checkout: self.home.join(checkout.clone()), repository })
    }
}

impl Origin {
    pub fn agents(&self, workspace: &Location, harness: &Location, path: &Location, folder: &Location) -> [Agent; 3] {
        [
            Agent::installing(&self.repository, path.clone(), folder.clone()),
            Agent::clearing(workspace, &self.checkout, path.clone(), folder.clone()),
            Agent::ending(harness, path.clone(), folder.clone()),
        ]
    }
}
