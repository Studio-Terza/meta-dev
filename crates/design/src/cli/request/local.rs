use std::collections::BTreeSet;

use design_ports::Agent;
use file_ports::{Location, Naming, Root, Text};
use gh_ports::{PullList, RecentRuns, Repository};
use invariants::Ignoring;
use json_ports::Decode;
use machine::{Answerer, Exhausted, Read, Refusal, Request};
use timer_ports::Wall;
use toml_ports::Toml;

use super::command::Seizing;
use super::ignored::Ignored;
use super::typed::Typed;

#[derive(json_derive::Foreign, Debug, Default, serde::Deserialize)]
pub struct Configured {
    checkout: Option<Location>,
    repository: Option<Repository>,
    queue: Option<Location>,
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
    const SPEC: &'static str = "toml";

    pub fn origin(&self) -> Option<Origin> {
        let repository = self.configured.repository.clone()?;
        self.configured.checkout.as_ref().map(|checkout| Origin { checkout: self.home.joined(checkout), repository })
    }

    pub fn typed(&self, file: &Location) -> Option<Typed> {
        let folder = self.configured.specs.as_ref().map(|specs| self.home.joined(specs));
        let beside = folder.is_some_and(|specs| file.parent() == Some(specs));
        if self.queue().as_ref() == Some(file) {
            Some(Typed::Queue)
        } else {
            let spec = beside && file.name(Naming::Extension) == Some(Location::from(Local::SPEC));
            spec.then_some(Typed::Spec)
        }
    }

    pub fn seizing(&self) -> Option<Seizing> {
        self.queue().map(Seizing::new)
    }

    pub fn reads(&self, specs: &BTreeSet<Location>) -> Vec<Read> {
        let folder = self.configured.specs.as_ref().map(|configured| self.home.below(configured));
        folder.map_or_default(|at| specs.iter().map(|spec| Read::new(at.joined(spec))).collect())
    }

    fn queue(&self) -> Option<Location> {
        self.configured.queue.as_ref().map(|queue| self.home.joined(queue))
    }
}

impl Origin {
    pub fn agents(&self, workspace: &Location, path: &Location) -> [Agent; 2] {
        [Agent::installing(&self.repository, path.clone()), Agent::clearing(workspace, &self.checkout, path.clone())]
    }

    pub fn listed<Listed: Decode>(&self) -> PullList<Listed> {
        PullList::new(self.repository.clone(), self.checkout.clone())
    }

    pub fn recent<Listed: Decode>(&self) -> RecentRuns<Listed> {
        RecentRuns::new(self.repository.clone(), self.checkout.clone())
    }
}
