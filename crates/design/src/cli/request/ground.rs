use std::ffi::{OsStr, OsString};
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use console_ports::{Environment, Variables};
use design_messages::{AgentId, PullNumber};
use file_ports::{Bytes, Directory, Filed, Files, Kind};
use grammar::Grammar;
use grammar::detail::{Cited, Heading, Spec};
use grammar::shell::{Merged, Target};
use grammar::spec_line::Attachment;
use invariants::Ignoring;
use port_core::{Port, Run};
use store_ports::Store;
use toml_ports::Toml;
use transcript_ports::{ClaudeCodeDir, SessionId};

use super::ignored::Ignored;
use super::local::{Local, Rooted};
use super::projects::{Kept, Located};
use super::queue::Queue;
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

    pub fn variable(&self, name: &OsStr) -> Option<OsString> {
        self.variables.variable(name)
    }

    pub fn store(&self) -> &'run S {
        self.store
    }

    pub fn files(&self) -> &F {
        &self.files
    }

    pub fn prepared(&self, directory: &Path) -> Result<Directory, Failure> {
        self.files.create_directories(directory).map_err(Failure::Files)
    }

    pub fn kind(&self, path: &Path) -> Kind {
        self.files.kind(&self.resolved(path))
    }

    pub fn queue(&self, file: &Rooted) -> Result<Queue, Failure> {
        self.files
            .read_text(&self.resolved(file.as_ref()))
            .ignoring(Ignored::Unqueued)
            .map_or(Ok(Queue::default()), |text| Toml::read(text.as_ref()).map_err(Failure::Unparsed))
    }

    pub fn queued(&self, file: &Rooted, queue: &Queue) -> Result<Filed, Failure> {
        let text = Toml::written(queue).map_err(Failure::Unwritten)?;
        self.files.write(&self.resolved(file.as_ref()), Bytes::new(text.into_bytes())).map_err(Failure::Unqueued)
    }

    pub fn titled(&self, specs: &Rooted, spec: &Attachment) -> Option<Heading> {
        let written = spec.to_string();
        let cited = Cited::read(&written)?;
        let text = self.files.read_text(&self.resolved(&specs.spec(cited.project()))).ignoring(Ignored::Untitled)?;
        Spec::read(text.as_ref()).ignoring(Ignored::Untitled)?.heading(cited.detail()).cloned()
    }

    pub fn written(&self, path: &Path) -> Option<Typed> {
        let file = self.resolved(path);
        let local = self.local();
        let queue = local.queue().map(|queue| self.resolved(queue.as_ref()));
        let specs = local.specs().map(|specs| self.resolved(specs.as_ref()));
        let spec =
            specs.filter(|folder| file.parent() == Some(folder.as_path())).and_then(|_folder| Rooted::project(&file));
        if file == self.configuration() {
            Some(Typed::Local)
        } else if queue.as_ref() == Some(&file) {
            Some(Typed::Queue)
        } else {
            spec.map(|_project| Typed::Spec)
        }
    }

    pub fn reread(&self, path: &Path, typed: Typed) -> Result<Typed, Unread> {
        let text = self.files.read_text(&self.resolved(path)).map_err(Unread::Unreadable)?;
        match typed {
            Typed::Local => Local::read(text.as_ref()).map(|_local| typed).map_err(Unread::Toml),
            Typed::Queue => Toml::read::<Queue>(text.as_ref()).map(|_queue| typed).map_err(Unread::Toml),
            Typed::Spec => Spec::read(text.as_ref()).map(|_spec| typed).map_err(Unread::Spec),
        }
    }

    pub fn workspace(&self) -> &Path {
        self.located.workspace()
    }

    pub fn settings(&self) -> PathBuf {
        self.located.settings()
    }

    pub fn harness(&self) -> Option<&Path> {
        self.located.harness()
    }

    pub fn transcript(&self, session: &SessionId) -> PathBuf {
        self.located.transcript(session)
    }

    pub fn subagent(&self, session: &SessionId, agent: &AgentId) -> PathBuf {
        self.located.subagent(session, agent)
    }

    pub fn scratchpad(&self, session: &SessionId) -> Option<PathBuf> {
        self.located.scratchpad(session)
    }

    pub fn resolved(&self, path: &Path) -> PathBuf {
        self.located.resolved(path)
    }

    pub fn rendered<'path>(&self, path: &'path Path) -> &'path Path {
        self.located.rendered(path)
    }

    pub fn local(&self) -> Local {
        let text = self.files.read_text(&self.configuration()).ignoring(Ignored::Unconfigured);
        text.map_or_default(|read| Local::written(read.as_ref()))
    }

    pub fn configuration(&self) -> PathBuf {
        self.located.kept(Kept::Local)
    }

    pub fn expanded(&self, target: &Target) -> Option<String> {
        target.resolved(|name| self.variable(OsStr::new(name)).and_then(|value| value.to_str().map(str::to_owned)))
    }

    pub fn merged(&self, merged: &Merged) -> Option<PullNumber> {
        let written = self.expanded(merged.pull()?)?;
        written.parse::<NonZeroU32>().ignoring(Ignored::Unnumbered).map(PullNumber::new)
    }

    pub fn transcripts(&self) -> Port<'run, ClaudeCodeDir<F>>
    where
        F: Clone,
    {
        self.run.port(self.located.transcripts(self.files.clone()))
    }
}
