use std::collections::BTreeSet;

use design_ports::Agent;
use file_ports::{Location, Root, Text};
use gh_ports::{PullList, RecentRuns, Repository};
use invariants::Ignoring;
use json_ports::Decode;
use machine::{Answerer, Exhausted, Read, Refusal, Request};
use timer_ports::Wall;
use toml_ports::Toml;

use super::ignored::Ignored;

#[derive(json_derive::Foreign, Debug, Default, serde::Deserialize)]
struct Configured {
    checkout: Option<Location>,
    repository: Option<Repository>,
    specs: Option<Location>,
}

#[derive(Debug)]
pub struct Local {
    home: Root,
    configured: Configured,
}

#[derive(Debug)]
pub struct Locals {
    home: Root,
    read: Read,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin {
    checkout: Location,
    repository: Repository,
}

impl Locals {
    pub fn new(file: Location, home: Root) -> Locals {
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

    fn answer<A: Answerer>(&self, answers: &A, now: &mut Wall) -> Result<Local, Exhausted> {
        self.read.answer(answers, now).map(|read| self.local(read))
    }
}

impl Local {
    pub fn origin(&self) -> Option<Origin> {
        let repository = self.configured.repository.clone()?;
        self.configured.checkout.as_ref().map(|checkout| Origin { checkout: self.home.joined(checkout), repository })
    }

    pub fn reads(&self, specs: &BTreeSet<Location>) -> Vec<Read> {
        let folder = self.configured.specs.as_ref().map(|configured| self.home.below(configured));
        folder.map_or_default(|at| specs.iter().map(|spec| Read::new(at.joined(spec))).collect())
    }
}

impl Origin {
    pub fn agents(&self, workspace: &Location, harness: &Location, path: &Location) -> [Agent; 3] {
        [
            Agent::installing(&self.repository, path.clone()),
            Agent::clearing(workspace, &self.checkout, path.clone()),
            Agent::ending(harness, path.clone()),
        ]
    }

    pub fn listed<Listed: Decode>(&self) -> PullList<Listed> {
        PullList::new(self.repository.clone(), self.checkout.clone())
    }

    pub fn recent<Listed: Decode>(&self) -> RecentRuns<Listed> {
        RecentRuns::new(self.repository.clone(), self.checkout.clone())
    }
}
