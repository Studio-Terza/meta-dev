use std::ffi::OsStr;
use std::num::NonZeroU32;

use console_ports::{Environment, Variables};
use design_ports::Agent;
use file_ports::{Location, Naming};
use gh_ports::{PullNumber, Repository};
use grammar::shell::{self, Merged, Target};
use invariants::Ignoring;
use pipeline::{Stepping, Walk};
use timer_ports::Wall;
use transcript_ports::{AgentId, ProjectSlug, SessionId};

use super::ignored::Ignored;
use super::local::Local;
use super::place::{Given, Place, Root};
use super::typed::Typed;
use crate::cli::failure::Failure;

#[derive(Debug)]
struct Joining(Place);

#[derive(Debug)]
pub struct Ground {
    home: Root,
    transcripts: Root,
    workspace: Root,
    harness: Option<Root>,
    variables: Variables,
    now: Wall,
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
}

impl Ground {
    const META: &'static str = ".meta";
    const STORE: &'static str = "design.sqlite";
    const AGENTS: &'static str = "agents";
    const LOCAL: &'static str = "local.toml";
    const TREE: &'static str = "rulings.json";
    const SAPLING: &'static str = "agents/recall-rulings.json";
    const RECONCILE: &'static str = "reconcile.lock";
    const CLAUDE: &'static str = ".claude";
    const PROJECTS: &'static str = "projects";
    const SETTINGS: &'static str = "settings.local.json";
    const TRANSCRIPT: &'static str = "jsonl";
    const AGENT: &'static str = "agent-";
    const SUBAGENTS: &'static str = "subagents";
    const SCRATCHPAD: &'static str = "scratchpad";
    const TASKS: &'static str = "tasks";
    const MEMORY: &'static str = "memory";
    const AGENTS_FOLDER: &'static str = "Library/LaunchAgents";
    const LISTED: &'static str = "plist";

    pub fn new(
        variables: Variables,
        now: Wall,
        workspace: Option<&Given>,
        harness: Option<&Given>,
    ) -> Result<Ground, Failure> {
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
        let slugged = |at: Location| at.to_str().map(ProjectSlug::of);
        let slug = root.at(slugged).ok_or(Failure::Unreadable)?;
        let projects = Location::from(Ground::CLAUDE).join(Ground::PROJECTS).join(Location::new(&slug));
        Ok(Ground {
            transcripts: Root::of(&home.joined(&Given::new(projects))),
            workspace: Root::of(&root),
            harness: harness.map(|given| Root::of(&home.joined(given))),
            home: Root::of(&home),
            variables,
            now,
        })
    }

    pub fn made<Held>(&self, built: impl FnOnce(Wall) -> Held) -> Held {
        built(self.now)
    }

    pub fn searched(&self) -> Option<Location> {
        let spelled: &'static str = Variable::Path.into();
        self.variables.variable(OsStr::new(spelled)).map(Location::from)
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

    pub fn listing(&self, transcripts: Transcripts) -> machine::List {
        match transcripts {
            Transcripts::Workspace => machine::List(self.transcripts.placed().file()),
            Transcripts::Every => {
                let projects = Location::from(Ground::CLAUDE).join(Ground::PROJECTS);
                machine::List(self.home.joined(&Given::new(projects)).file())
            }
        }
    }

    pub fn subagents(entry: &machine::File) -> Option<machine::List> {
        entry.at(|at| {
            let folded = at.name(Naming::Extension).is_none();
            folded.then(|| machine::List(machine::File::new(at.join(Ground::SUBAGENTS))))
        })
    }

    pub fn transcript(&self, session: &SessionId) -> Place {
        self.transcripts.joined(&Given::new(Location::from(format!("{session}.{}", Ground::TRANSCRIPT))))
    }

    pub fn homed(&self, homed: Homed) -> Place {
        match homed {
            Homed::Memory => self.transcripts.joined(&Given::new(Location::from(Ground::MEMORY))),
            Homed::Agent => {
                let file = format!("{}.{}", Agent::LABEL, Ground::LISTED);
                self.home.joined(&Given::new(Location::from(Ground::AGENTS_FOLDER).join(file)))
            }
        }
    }

    pub fn subagent(&self, session: &SessionId, agent: &AgentId) -> Place {
        let named = format!("{}{agent}.{}", Ground::AGENT, Ground::TRANSCRIPT);
        let within = [session.to_string().as_str(), Ground::SUBAGENTS, named.as_str()].iter().collect::<Location>();
        self.transcripts.joined(&Given::new(within))
    }

    pub fn own(&self, session: &SessionId) -> Vec<Place> {
        let transcripts = self.transcripts.placed();
        let base = self.harness.as_ref().zip(transcripts.named(Naming::Whole).map(|named| named.shown()));
        base.map_or_default(|(root, slug)| {
            let named = session.to_string();
            let harness = root.placed();
            [Ground::SCRATCHPAD, Ground::TASKS]
                .into_iter()
                .map(|own| {
                    let parts = [OsStr::new(slug.read()), OsStr::new(&named), OsStr::new(own)];
                    let within = parts.iter().collect::<Location>();
                    harness.joined(&Given::new(within))
                })
                .collect()
        })
    }

    pub fn kept(&self, kept: Kept) -> Place {
        self.workspace.joined(&kept.within())
    }

    pub fn workspace(&self) -> Place {
        self.workspace.placed()
    }

    pub fn harness(&self) -> Option<Place> {
        self.harness.as_ref().map(Root::placed)
    }

    pub fn resolved(&self, given: &Given) -> Place {
        self.home.joined(given)
    }

    pub fn rendered(&self, place: &Place) -> Given {
        place.rendered(&self.home.placed())
    }

    pub fn merged(&self, merged: &Merged) -> Option<PullNumber> {
        let written = self.expanded(merged.pull.as_ref()?)?.shown();
        written.read().parse::<NonZeroU32>().ignoring(Ignored::Unnumbered).map(PullNumber::new)
    }

    pub fn owned(&self, merged: &Merged) -> Option<Repository> {
        let written = self.expanded(merged.repository.as_ref()?)?.shown();
        written.read().parse::<Repository>().ignoring(Ignored::Unowned)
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
                let expanded: Option<Vec<Given>> = steps.iter().map(|step| self.expanded(step)).collect();
                expanded.map(|parts| Walk::stepped(Joining(cwd.clone()), parts).0)
            }
            shell::Directory::Unknown => None,
        }
    }
}

impl Stepping for Joining {
    type Item = Given;

    fn stepped(self, step: Given) -> Joining {
        Joining(self.0.joined(&step))
    }
}

impl Kept {
    pub fn within(self) -> Given {
        let (folder, name) = match self {
            Kept::Store => (Ground::META, Ground::STORE),
            Kept::Agents => (Ground::META, Ground::AGENTS),
            Kept::Local => (Ground::META, Ground::LOCAL),
            Kept::Settings => (Ground::CLAUDE, Ground::SETTINGS),
            Kept::Tree => (Ground::META, Ground::TREE),
            Kept::Sapling => (Ground::META, Ground::SAPLING),
            Kept::Reconcile => (Ground::META, Ground::RECONCILE),
        };
        Given::new([folder, name].iter().collect())
    }
}
