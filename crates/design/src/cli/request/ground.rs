use std::ffi::OsStr;

use claude_ports::{Opened, Session};
use console_ports::{Environment, Variables};
use design_ports::{Agent, AgentLoad, AgentUnload};
use file_ports::{Location, Naming, Root, Text};
use gh_ports::{PullNumber, Repository};
use grammar::shell::{self, Merged, Target};
use id_ports::UserId;
use machine::{List, Refusal, Stat};
use newtype::Newtype;
use pipeline::{Stepping, Walk};
use timer_ports::Timeout;
use transcript_ports::{Body, ProjectSlug, SessionId};

use super::command::{Config, Harness, Ledger, Outputs, Site, Spent, Watcher};
use super::local::{Local, Locals};
use super::queue::Queue;
use super::spec::Spec;
use super::typed::Typed;
use crate::cli::failure::Failure;

#[derive(Debug)]
struct Joining(Location);

#[derive(Debug)]
pub struct Ground {
    home: Root,
    transcripts: Root,
    workspace: Root,
    harness: Option<Root>,
    variables: Variables,
    config: Config,
}

#[derive(strum::IntoStaticStr, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "UPPERCASE")]
enum Variable {
    Home,
    Pwd,
    Path,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Transcripts {
    Workspace,
    Every,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Homed {
    Memory,
    Agent,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kept {
    Store,
    Agents,
    Local,
    Settings,
    Tree,
    Sapling,
    Reconcile,
    Record,
}

impl Ground {
    const META: &'static str = ".meta";
    const STORE: &'static str = "design.sqlite";
    const AGENTS: &'static str = "agents";
    const LOCAL: &'static str = "local.toml";
    const TREE: &'static str = "rulings.json";
    const SAPLING: &'static str = "agents/recall-rulings.json";
    const RECONCILE: &'static str = "reconcile.lock";
    const CRATE: &'static str = "crates/design";
    const RECORD: &'static str = "recall.toml";
    const CLAUDE: &'static str = ".claude";
    const PROJECTS: &'static str = "projects";
    const SETTINGS: &'static str = "settings.local.json";
    const TRANSCRIPT: &'static str = "jsonl";
    const SUBAGENTS: &'static str = "subagents";
    const MEMORY: &'static str = "memory";
    const AGENTS_FOLDER: &'static str = "Library/LaunchAgents";
    const LISTED: &'static str = "plist";

    pub fn new(
        variables: Variables,
        config: Config,
        workspace: Option<&Location>,
        harness: Option<&Location>,
    ) -> Result<Ground, Failure> {
        let named = |variable: Variable| {
            let spelled: &'static str = variable.into();
            variables.variable(OsStr::new(spelled)).map(Location::from)
        };
        let home = named(Variable::Home).map(Root::from).ok_or(Failure::Homeless)?;
        let chosen = match (workspace, named(Variable::Pwd)) {
            (Some(given), here) => Ok(here.unwrap_or_default().join(given)),
            (None, Some(here)) => Ok(here),
            (None, None) => Err(Failure::Unwhere),
        }?;
        let root = chosen.normalized();
        let slug = root.to_str().map(ProjectSlug::of).ok_or(Failure::Unreadable)?;
        Ok(Ground {
            transcripts: home.below(&Ground::projects().join(Location::new(&slug))),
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

    pub fn agent(&self) -> Result<Text, Failure> {
        let spelled: &'static str = Variable::Path.into();
        let path = self.variables.variable(OsStr::new(spelled)).map(Location::from).ok_or(Failure::Pathless)?;
        Agent::reconciling(Location::from(&self.workspace), path).listed().map_err(Failure::Unlisted)
    }

    pub fn unload(&self) -> AgentUnload {
        AgentUnload::new(self.homed(Homed::Agent), Location::from(&self.workspace))
    }

    pub fn load(&self) -> AgentLoad {
        AgentLoad::new(self.homed(Homed::Agent), Location::from(&self.workspace))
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

    pub fn site(&self) -> Site {
        Site::new(self.workspace.below(&Kept::Agents.within()), self.workspace.clone())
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

    pub fn homed(&self, homed: Homed) -> Location {
        match homed {
            Homed::Memory => self.transcripts.joined(&Location::from(Ground::MEMORY)),
            Homed::Agent => {
                let file = format!("{}.{}", Agent::LABEL, Ground::LISTED);
                self.home.joined(&Location::from(Ground::AGENTS_FOLDER).join(file))
            }
        }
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

    pub fn merged(&self, merged: &Merged) -> Option<PullNumber> {
        merged.numbered(|name| self.variables.spelled(name)).map(PullNumber::new)
    }

    pub fn owned(&self, merged: &Merged) -> Option<Repository> {
        merged.housed(|name| self.variables.spelled(name))
    }

    pub fn expanded(&self, target: &Target) -> Option<Location> {
        target.resolved(|name| self.variables.spelled(name)).map(Location::from)
    }

    pub fn directed(&self, cwd: &Location, directory: &shell::Directory) -> Option<Location> {
        match directory {
            shell::Directory::Started => Some(cwd.clone()),
            shell::Directory::Changed(steps) => {
                let expanded: Option<Vec<Location>> = steps.iter().map(|step| self.expanded(step)).collect();
                expanded.map(|parts| Walk::stepped(Joining(cwd.clone()), parts).0)
            }
            shell::Directory::Unknown => None,
        }
    }

    fn projects() -> Location {
        Location::from(Ground::CLAUDE).join(Ground::PROJECTS)
    }
}

impl Stepping for Joining {
    type Item = Location;

    fn stepped(self, step: Location) -> Joining {
        Joining(self.0.join(step))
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
            Kept::Reconcile => (Ground::META, Ground::RECONCILE),
            Kept::Record => (Ground::CRATE, Ground::RECORD),
        };
        [folder, name].iter().collect()
    }
}
