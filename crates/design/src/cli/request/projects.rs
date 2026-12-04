use std::ffi::OsStr;

use console_ports::Environment;
use file_ports::{Location, Naming};
use newtype::Wrapping;
use transcript_ports::{AgentId, ProjectSlug, SessionId};

use super::place::{Given, Place};
use crate::cli::failure::Failure;

#[derive(Debug)]
pub struct Projects;

#[derive(strum::IntoStaticStr, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "UPPERCASE")]
enum Variable {
    Home,
    Pwd,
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
}

#[derive(Clone, Debug)]
pub struct Located {
    home: Place,
    transcripts: Place,
    workspace: Place,
    harness: Option<Place>,
}

impl Located {
    const META: &'static str = ".meta";
    const STORE: &'static str = "design.sqlite";
    const AGENTS: &'static str = "agents";
    const LOCAL: &'static str = "local.toml";
    const CLAUDE: &'static str = ".claude";
    const PROJECTS: &'static str = "projects";
    const SETTINGS: &'static str = "settings.local.json";
    const TRANSCRIPT: &'static str = "jsonl";
    const AGENT: &'static str = "agent-";
    const SUBAGENTS: &'static str = "subagents";
    const SCRATCHPAD: &'static str = "scratchpad";
    const TASKS: &'static str = "tasks";

    pub fn listing(&self, transcripts: Transcripts) -> machine::List {
        match transcripts {
            Transcripts::Workspace => machine::List(self.transcripts.file()),
            Transcripts::Every => {
                let projects = Location::from(Self::CLAUDE).join(Self::PROJECTS);
                machine::List(self.home.joined(&Given::new(projects)).file())
            }
        }
    }

    pub fn transcript(&self, session: &SessionId) -> Place {
        self.transcripts.joined(&Given::new(Location::from(format!("{session}.{}", Self::TRANSCRIPT))))
    }

    pub fn subagent(&self, session: &SessionId, agent: &AgentId) -> Place {
        let named = format!("{}{agent}.{}", Self::AGENT, Self::TRANSCRIPT);
        let within = [session.to_string().as_str(), Self::SUBAGENTS, named.as_str()].iter().collect::<Location>();
        self.transcripts.joined(&Given::new(within))
    }

    pub fn own(&self, session: &SessionId) -> Vec<Place> {
        let base = self.harness.as_ref().zip(self.transcripts.inner().name(Naming::Whole));
        base.map_or_default(|(harness, slug)| {
            let named = session.to_string();
            [Self::SCRATCHPAD, Self::TASKS]
                .into_iter()
                .map(|own| {
                    let within = [slug, OsStr::new(&named), OsStr::new(own)].iter().collect::<Location>();
                    harness.joined(&Given::new(within))
                })
                .collect()
        })
    }

    pub fn kept(&self, kept: Kept) -> Place {
        self.workspace.joined(&kept.within())
    }

    pub fn workspace(&self) -> &Place {
        &self.workspace
    }

    pub fn harness(&self) -> Option<&Place> {
        self.harness.as_ref()
    }

    pub fn resolved(&self, given: &Given) -> Place {
        self.home.joined(given)
    }

    pub fn rendered(&self, place: &Place) -> Given {
        place.rendered(&self.home)
    }
}

impl Kept {
    pub fn within(self) -> Given {
        let (folder, name) = match self {
            Kept::Store => (Located::META, Located::STORE),
            Kept::Agents => (Located::META, Located::AGENTS),
            Kept::Local => (Located::META, Located::LOCAL),
            Kept::Settings => (Located::CLAUDE, Located::SETTINGS),
        };
        Given::new([folder, name].iter().collect())
    }
}

impl Projects {
    pub fn located(
        variables: &impl Environment,
        workspace: Option<&Given>,
        harness: Option<&Given>,
    ) -> Result<Located, Failure> {
        let named = |variable: Variable| {
            let spelled: &'static str = variable.into();
            variables.variable(OsStr::new(spelled)).map(|value| Place::new(Location::from(value)))
        };
        let home = named(Variable::Home).ok_or(Failure::Homeless)?;
        let chosen = match (workspace, named(Variable::Pwd)) {
            (Some(given), here) => Ok(here.unwrap_or_else(|| Place::new(Location::default())).joined(given)),
            (None, Some(here)) => Ok(here),
            (None, None) => Err(Failure::Unwhere),
        }?;
        let root = chosen.normalised();
        let slug = root.inner().to_str().map(ProjectSlug::of).ok_or(Failure::Unreadable)?;
        let projects = Location::from(Located::CLAUDE).join(Located::PROJECTS).join(Location::new(&slug));
        Ok(Located {
            transcripts: home.joined(&Given::new(projects)),
            workspace: root,
            harness: harness.map(|given| home.joined(given)),
            home,
        })
    }
}
