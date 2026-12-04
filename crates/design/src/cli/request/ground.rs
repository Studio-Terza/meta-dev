use std::ffi::OsStr;
use std::num::NonZeroU32;

use console_ports::{Environment, Variables};
use file_ports::Location;
use gh_ports::PullNumber;
use grammar::shell::{self, Merged, Target};
use invariants::Ignoring;
use newtype::Wrapping;
use transcript_ports::{AgentId, SessionId};

use super::ignored::Ignored;
use super::local::Local;
use super::place::{Given, Place};
use super::projects::{Kept, Located, Transcripts};
use super::typed::Typed;

#[derive(Debug)]
pub struct Ground<'run> {
    located: Located,
    variables: &'run Variables,
}

impl<'run> Ground<'run> {
    pub fn new(located: Located, variables: &'run Variables) -> Ground<'run> {
        Ground { located, variables }
    }

    pub fn typed(&self, given: &Given, local: &Local) -> Option<Typed> {
        let file = self.resolved(given);
        let queue = local.queue.as_ref().map(|queue| self.resolved(queue));
        let specs = local.specs.as_ref().map(|specs| self.resolved(specs));
        let spec = specs.filter(|folder| file.parent().as_ref() == Some(folder)).and_then(|_folder| file.spec_file());
        if file == self.kept(Kept::Local) {
            Some(Typed::Local)
        } else if queue.as_ref() == Some(&file) {
            Some(Typed::Queue)
        } else {
            spec.map(|_spec| Typed::Spec)
        }
    }

    pub fn workspace(&self) -> &Place {
        self.located.workspace()
    }

    pub fn kept(&self, kept: Kept) -> Place {
        self.located.kept(kept)
    }

    pub fn harness(&self) -> Option<&Place> {
        self.located.harness()
    }

    pub fn listing(&self, transcripts: Transcripts) -> machine::List {
        self.located.listing(transcripts)
    }

    pub fn transcript(&self, session: &SessionId) -> Place {
        self.located.transcript(session)
    }

    pub fn subagent(&self, session: &SessionId, agent: &AgentId) -> Place {
        self.located.subagent(session, agent)
    }

    pub fn own(&self, session: &SessionId) -> Vec<Place> {
        self.located.own(session)
    }

    pub fn resolved(&self, given: &Given) -> Place {
        self.located.resolved(given)
    }

    pub fn rendered(&self, place: &Place) -> Given {
        self.located.rendered(place)
    }

    pub fn merged(&self, merged: &Merged) -> Option<PullNumber> {
        let written = self.expanded(merged.pull()?)?;
        written.inner().to_str()?.parse::<NonZeroU32>().ignoring(Ignored::Unnumbered).map(PullNumber::new)
    }

    pub fn expanded(&self, target: &Target) -> Option<Given> {
        let written = target.resolved(|name| {
            self.variables.variable(OsStr::new(name)).and_then(|value| value.to_str().map(str::to_owned))
        });
        written.map(|text| Given::new(Location::from(text)))
    }

    pub fn directed(&self, cwd: &Place, directory: &shell::Directory) -> Option<Place> {
        match directory {
            shell::Directory::Started => Some(cwd.clone()),
            shell::Directory::Changed(steps) => {
                steps.iter().try_fold(cwd.clone(), |base, step| Some(base.joined(&self.expanded(step)?)))
            }
            shell::Directory::Unknown => None,
        }
    }
}
