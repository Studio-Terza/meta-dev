use claude_ports::{Opened, Session};
use console_ports::{Known, Variables};
use design_ports::Agent;
use file_ports::{Location, Naming, Root};
use id_ports::UserId;
use machine::{List, Refusal, Stat};
use timer_ports::Timeout;
use transcript_ports::{Body, ProjectSlug, SessionId};

use super::command::{Config, Harness, Ledger, Outputs, Spent, Watcher};
use super::local::{Local, Locals, Origin};
use super::queue::Queue;
use super::spec::Spec;
use super::typed::Typed;
use crate::cli::failure::Failure;

#[derive(Debug)]
pub struct Ground {
    home: Root,
    transcripts: Root,
    workspace: Root,
    harness: Option<Root>,
    variables: Variables,
    config: Config,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transcripts {
    Workspace,
    Every,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kept {
    Store,
    Agents,
    Local,
    Settings,
    Tree,
    Sapling,
    Record,
}

impl Ground {
    const META: &'static str = ".meta";
    const STORE: &'static str = "design.sqlite";
    const AGENTS: &'static str = "agents";
    const LOCAL: &'static str = "local.toml";
    const TREE: &'static str = "rulings.json";
    const SAPLING: &'static str = "agents/recall-rulings.json";
    const CRATE: &'static str = "crates/design";
    const RECORD: &'static str = "recall.toml";
    const CLAUDE: &'static str = ".claude";
    const PROJECTS: &'static str = "projects";
    const SETTINGS: &'static str = "settings.local.json";
    const TRANSCRIPT: &'static str = "jsonl";
    const SUBAGENTS: &'static str = "subagents";
    const MEMORY: &'static str = "memory";
    const LAUNCHED: &'static str = "Library/LaunchAgents";

    pub fn new(
        variables: Variables,
        config: Config,
        workspace: Option<&Location>,
        harness: Option<&Location>,
    ) -> Result<Ground, Failure> {
        let home = variables.located(Known::Home).map(Root::from).ok_or(Failure::Homeless)?;
        let chosen = match (workspace, variables.located(Known::Pwd)) {
            (Some(given), here) => Ok(here.unwrap_or_default().join(given.clone())),
            (None, Some(here)) => Ok(here),
            (None, None) => Err(Failure::Unwhere),
        }?;
        let root = chosen.normalized();
        let slug = root.called::<ProjectSlug>(Naming::Path).ok_or(Failure::Unreadable)?;
        Ok(Ground {
            transcripts: home.below(&Ground::projects().join(slug.to_string())),
            workspace: Root::from(root),
            harness: harness.map(|given| home.below(given)),
            home,
            variables,
            config,
        })
    }

    pub fn watcher(&self, log: Option<&Location>) -> Watcher {
        self.config.watcher(log.map(|given| self.resolved(given)))
    }

    pub fn outputs(&self, listed: Vec<Result<Vec<Location>, Refusal>>) -> Outputs {
        self.config.outputs(listed)
    }

    pub fn ledger(&self, spent: &Spent, specs: &[Spec]) -> Ledger {
        self.config.ledger(spent, specs)
    }

    pub fn agents(&self, origin: &Origin) -> Result<[Agent; 2], Failure> {
        let path = self.variables.located(Known::Path).ok_or(Failure::Pathless)?;
        Ok(origin.agents(&Location::from(&self.workspace), &path))
    }

    pub fn launched(&self) -> Location {
        self.home.joined(&Location::from(Ground::LAUNCHED))
    }

    pub fn typed(&self, given: &Location, local: &Local) -> Option<Typed> {
        let file = self.resolved(given);
        if file == self.kept(Kept::Local) { Some(Typed::Local) } else { local.typed(&file) }
    }

    pub fn locals(&self) -> Locals {
        Locals::new(self.kept(Kept::Local), self.home.clone())
    }

    pub fn stats(&self, queue: &Queue) -> Vec<Stat> {
        queue.stats(&self.home)
    }

    pub fn user(&self) -> UserId {
        UserId::new(Location::from(&self.workspace))
    }

    pub fn harnessed(&self) -> Option<Location> {
        self.harness.as_ref().map(|root| self.rendered(&Location::from(root)))
    }

    pub fn folders(&self, session: &SessionId) -> Vec<List> {
        Harness::folders(self.harness.as_ref(), &self.transcript(session))
    }

    pub fn session(&self, said: &Body, opened: Opened, brief: &Location, cap: Timeout) -> Session {
        Session::new(said, opened, &self.resolved(brief), cap, &Location::from(&self.workspace))
    }

    pub fn listing(&self, transcripts: Transcripts) -> List {
        List::new(match transcripts {
            Transcripts::Workspace => self.transcripts.clone(),
            Transcripts::Every => self.home.below(&Ground::projects()),
        })
    }

    pub fn subagents(session: &Location) -> Option<List> {
        let folder = || List::new(Root::from(session.join(Ground::SUBAGENTS)));
        session.name(Naming::Extension).is_none().then(folder)
    }

    pub fn transcript(&self, session: &SessionId) -> Location {
        self.transcripts.joined(&Location::from(format!("{session}.{}", Ground::TRANSCRIPT)))
    }

    pub fn memory(&self) -> Location {
        self.transcripts.joined(&Location::from(Ground::MEMORY))
    }

    pub fn kept(&self, kept: Kept) -> Location {
        self.workspace.joined(&kept.within())
    }

    pub fn resolved(&self, given: &Location) -> Location {
        self.home.joined(given)
    }

    pub fn rendered(&self, place: &Location) -> Location {
        self.home.relative(place)
    }

    fn projects() -> Location {
        Location::from(Ground::CLAUDE).join(Ground::PROJECTS)
    }
}

impl Kept {
    pub fn within(self) -> Location {
        let (folder, name) = match self {
            Kept::Store => (Ground::META, Ground::STORE),
            Kept::Agents => (Ground::META, Ground::AGENTS),
            Kept::Local => (Ground::META, Ground::LOCAL),
            Kept::Settings => (Ground::CLAUDE, Ground::SETTINGS),
            Kept::Tree => (Ground::META, Ground::TREE),
            Kept::Sapling => (Ground::META, Ground::SAPLING),
            Kept::Record => (Ground::CRATE, Ground::RECORD),
        };
        Location::from(folder).join(name)
    }
}
