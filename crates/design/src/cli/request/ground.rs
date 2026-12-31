use claude_ports::{Opened, Session};
use console_ports::{Known, Variables};
use design_ports::Agent;
use file_ports::{Location, Naming, Root};
use id_ports::UserId;
use machine::List;
use remember::Places;
use timer_ports::Timeout;
use transcript_ports::{Body, ProjectSlug};

use super::command::{Config, Ledger, Spent, Watcher};
use super::local::{Local, Locals, Origin};
use super::spec::Spec;
use super::typed::Typed;
use crate::cli::failure::Failure;

#[derive(Debug)]
pub struct Ground {
    home: Root,
    transcripts: Root,
    workspace: Root,
    harness: Option<Root>,
    tasks: Option<Root>,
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
    Local,
    Settings,
    Record,
}

impl Ground {
    const META: &'static str = ".meta";
    const STORE: &'static str = "design.sqlite";
    const LOCAL: &'static str = "local.toml";
    const REMEMBER: &'static str = "crates/remember";
    const RECORD: &'static str = "recall.toml";
    const CLAUDE: &'static str = ".claude";
    const PROJECTS: &'static str = "projects";
    const SETTINGS: &'static str = "settings.local.json";
    const SUBAGENTS: &'static str = "subagents";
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
        let named = root.called::<ProjectSlug>(Naming::Path).ok_or(Failure::Unreadable)?;
        let slug = Location::from(named.to_string());
        let harnessed = harness.map(|given| home.below(given));
        Ok(Ground {
            transcripts: home.below(&Ground::projects().join(slug.clone())),
            workspace: Root::from(root),
            tasks: harnessed.as_ref().map(|folder| folder.below(&slug)),
            harness: harnessed,
            home,
            variables,
            config,
        })
    }

    pub fn watcher(&self, log: Option<&Location>) -> Watcher {
        self.config.watcher(log.map(|given| self.resolved(given)))
    }

    pub fn places(&self) -> Places {
        let meta = self.workspace.below(&Location::from(Ground::META));
        Places::new(self.home.clone(), self.transcripts.clone(), self.tasks.clone(), meta)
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

    pub fn user(&self) -> UserId {
        UserId::new(Location::from(&self.workspace))
    }

    pub fn harnessed(&self) -> Option<Location> {
        self.harness.as_ref().map(|root| self.rendered(&Location::from(root)))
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
            Kept::Local => (Ground::META, Ground::LOCAL),
            Kept::Settings => (Ground::CLAUDE, Ground::SETTINGS),
            Kept::Record => (Ground::REMEMBER, Ground::RECORD),
        };
        Location::from(folder).join(name)
    }
}
