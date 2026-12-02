use std::ffi::OsStr;
use std::num::NonZeroU32;
use std::path::PathBuf;

use console_ports::{Environment, Variables};
use design_messages::AgentId;
use file_ports::{Bytes, Directory, Filed, Files, Kind};
use gh_ports::PullNumber;
use grammar::detail::{Heading, Spec};
use grammar::shell::{self, Merged, Target};
use invariants::Ignoring;
use newtype::Wrapping;
use port_core::{Port, Run};
use store_ports::Store;
use toml_ports::Toml;
use transcript_ports::{ClaudeCodeDir, SessionId};

use super::ignored::Ignored;
use super::local::Local;
use super::place::{Given, Place};
use super::projects::{Kept, Located};
use super::queue::{Detail, Queue};
use super::typed::{Typed, Unread};
use crate::cli::failure::Failure;

#[derive(Debug)]
pub struct Ground<'run, F: Files, S: Store> {
    run: &'run Run,
    files: F,
    located: Located,
    store: &'run S,
    variables: &'run Variables,
}

impl<'run, F: Files, S: Store> Ground<'run, F, S> {
    pub fn new(
        run: &'run Run,
        files: F,
        located: Located,
        store: &'run S,
        variables: &'run Variables,
    ) -> Ground<'run, F, S> {
        Ground { run, files, located, store, variables }
    }

    pub fn store(&self) -> &'run S {
        self.store
    }

    pub fn files(&self) -> &F {
        &self.files
    }

    pub fn prepared(&self, directory: &Place) -> Result<Directory, Failure> {
        self.files.create_directories(directory.inner()).map_err(Failure::Files)
    }

    pub fn kind(&self, place: &Place) -> Kind {
        self.files.kind(place.inner())
    }

    pub fn queue(&self, file: &Given) -> Result<Queue, Failure> {
        self.files
            .read_text(self.resolved(file).inner())
            .ignoring(Ignored::Unqueued)
            .map_or(Ok(Queue::default()), |text| Toml::read(text.read()).map_err(Failure::Unparsed))
    }

    pub fn queued(&self, file: &Given, queue: &Queue) -> Result<Filed, Failure> {
        let text = Toml::written(queue).map_err(Failure::Unwritten)?;
        self.files.write(self.resolved(file).inner(), Bytes::new(text.into_bytes())).map_err(Failure::Unqueued)
    }

    pub fn titled(&self, specs: &Given, spec: &Detail) -> Option<Heading> {
        let file = self.resolved(&specs.spec(spec.project()));
        let text = self.files.read_text(file.inner()).ignoring(Ignored::Untitled)?;
        Spec::read(text.read()).ignoring(Ignored::Untitled)?.heading(spec.detail().into_inner()).cloned()
    }

    pub fn written(&self, given: &Given) -> Option<Typed> {
        let file = self.resolved(given);
        let local = self.local();
        let queue = local.queue.map(|queue| self.resolved(&queue));
        let specs = local.specs.map(|specs| self.resolved(&specs));
        let spec = specs.filter(|folder| file.parent().as_ref() == Some(folder)).and_then(|_folder| file.spec_file());
        if file == self.kept(Kept::Local) {
            Some(Typed::Local)
        } else if queue.as_ref() == Some(&file) {
            Some(Typed::Queue)
        } else {
            spec.map(|_spec| Typed::Spec)
        }
    }

    pub fn reread(&self, given: &Given, typed: Typed) -> Result<Typed, Unread> {
        let text = self.files.read_text(self.resolved(given).inner()).map_err(Unread::Unreadable)?;
        match typed {
            Typed::Local => Local::read(&text).map(|_local| typed).map_err(Unread::Toml),
            Typed::Queue => Toml::read::<Queue>(text.read()).map(|_queue| typed).map_err(Unread::Toml),
            Typed::Spec => Spec::read(text.read()).map(|_spec| typed).map_err(Unread::Spec),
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

    pub fn local(&self) -> Local {
        let text = self.files.read_text(self.kept(Kept::Local).inner()).ignoring(Ignored::Unconfigured);
        text.map_or_default(|read| Local::written(&read))
    }

    pub fn merged(&self, merged: &Merged) -> Option<PullNumber> {
        let written = self.expanded(merged.pull()?)?;
        written.inner().to_str()?.parse::<NonZeroU32>().ignoring(Ignored::Unnumbered).map(PullNumber::new)
    }

    pub fn expanded(&self, target: &Target) -> Option<Given> {
        let written = target.resolved(|name| {
            self.variables.variable(OsStr::new(name)).and_then(|value| value.to_str().map(str::to_owned))
        });
        written.map(|text| Given::new(PathBuf::from(text)))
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

    pub fn transcripts(&self) -> Port<'run, ClaudeCodeDir<F>>
    where
        F: Clone,
    {
        self.run.port(self.located.transcripts(self.files.clone()))
    }
}
