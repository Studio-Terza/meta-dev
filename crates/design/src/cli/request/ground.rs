use claude_ports::{Opened, Session};
use console_ports::{Known, Variables};
use design_messages::StreamSchema;
use design_ports::{Agent, AgentUnload};
use file_ports::{Location, Naming, Text};
use id_ports::UserId;
use machine::{Answerer, Crew, Make, Read, Write};
use remember::Places;
use spec::{Edit, Misread, Typed};
use sqlite_ports::Sqlite;
use timer_ports::Timeout;
use transcript_ports::{Body, ProjectSlug};
use worktrees::Clearing;

use super::command::Identified;
use super::local::{Locals, Origin};
use crate::cli::failure::Failure;

#[derive(Debug)]
pub struct Ground {
    home: Location,
    transcripts: Location,
    workspace: Location,
    harness: Option<Location>,
    tasks: Option<Location>,
    variables: Variables,
}

impl Ground {
    const META: &'static str = ".meta";
    const STORE: &'static str = ".meta/design.sqlite";
    const LOCAL: &'static str = ".meta/local.toml";
    const RECORD: &'static str = "crates/remember/recall.toml";
    const CLAUDE: &'static str = ".claude";
    const PROJECTS: &'static str = ".claude/projects";
    const SETTINGS: &'static str = ".claude/settings.local.json";
    const LAUNCHED: &'static str = "Library/LaunchAgents";

    pub fn new(
        variables: Variables,
        workspace: Option<&Location>,
        harness: Option<&Location>,
    ) -> Result<Ground, Failure> {
        let home = variables.located(Known::Home).ok_or(Failure::Homeless)?;
        let chosen = match (workspace, variables.located(Known::Pwd)) {
            (Some(given), here) => Ok(here.unwrap_or_default().join(given.clone())),
            (None, Some(here)) => Ok(here),
            (None, None) => Err(Failure::Unwhere),
        }?;
        let root = chosen.normalized();
        let slug = root.called::<ProjectSlug>(Naming::Path).ok_or(Failure::Unreadable)?.to_string();
        let harnessed = harness.map(|given| home.join(given.clone()));
        Ok(Ground {
            transcripts: home.join(Ground::PROJECTS).join(slug.clone()),
            workspace: root,
            tasks: harnessed.as_ref().map(|folder| folder.join(slug)),
            harness: harnessed,
            home,
            variables,
        })
    }

    pub fn crew(&self) -> Crew<Sqlite> {
        Crew::new(Sqlite::file::<StreamSchema>(&self.workspace.join(Ground::STORE)))
    }

    pub fn places(&self) -> Places {
        Places::new(self.transcripts.clone(), self.tasks.clone(), self.workspace.join(Ground::META))
    }

    pub fn record(&self) -> Read {
        Read::new(self.workspace.join(Ground::RECORD))
    }

    pub fn reread(&self, edit: Edit, answers: &impl Answerer) -> Result<Option<Typed>, Misread> {
        edit.answered(self.home.clone(), self.workspace.join(Ground::LOCAL), answers)
    }

    pub fn clearing(&self, checkout: Location) -> Clearing {
        Clearing::new(self.home.join(checkout))
    }

    pub fn session(&self, said: &Body, opened: Opened, brief: Location, cap: Timeout) -> Session {
        Session::new(said, opened, &self.home.join(brief), cap, &self.workspace)
    }

    pub fn installing(&self) -> Identified<'_> {
        Identified::within(self, self.harness.as_ref().map(|folder| self.home.relative(folder)))
    }

    pub fn user(&self) -> UserId {
        UserId::new(self.workspace.clone())
    }

    pub fn locals(&self) -> Locals {
        Locals::new(self.workspace.join(Ground::LOCAL), self.home.clone())
    }

    pub fn configuring(&self) -> Make {
        Make::new(self.workspace.join(Ground::CLAUDE))
    }

    pub fn settings(&self) -> Read {
        Read::new(self.workspace.join(Ground::SETTINGS))
    }

    pub fn settled(&self, settings: Text) -> Write {
        Write::new(self.workspace.join(Ground::SETTINGS), settings)
    }

    pub fn launching(&self) -> Make {
        Make::new(self.home.join(Ground::LAUNCHED))
    }

    pub fn agents(&self, origin: &Origin, harness: Location) -> Result<[Agent; 3], Failure> {
        let path = self.variables.located(Known::Path).ok_or(Failure::Pathless)?;
        Ok(origin.agents(&self.workspace, &self.home.join(harness), &path, &self.home.join(Ground::LAUNCHED)))
    }

    pub fn retired(&self) -> AgentUnload {
        Agent::retired(self.home.join(Ground::LAUNCHED))
    }
}
