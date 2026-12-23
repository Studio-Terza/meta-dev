use console_ports::Variables;
use design_ports::Label;
use file_ports::{Location, Naming, Text};
use gh_ports::{PullNumber, Repository};
use grammar::shell::{self, Merged, Target};
use invariants::Ignoring;
use machine::{File, List};
use number_ports::Ordinal;
use pipeline::{Stepping, Walk};
use timer_ports::Wall;
use transcript_ports::{ProjectSlug, SessionId};

use super::ignored::Ignored;
use super::local::Local;
use super::place::{Format, Given, Place, Root, Spot};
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

#[derive(strum::Display, Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(strum::Display, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kept {
    #[strum(serialize = ".meta/design.sqlite")]
    Store,
    #[strum(serialize = ".meta/agents")]
    Agents,
    #[strum(serialize = ".meta/local.toml")]
    Local,
    #[strum(serialize = ".claude/settings.local.json")]
    Settings,
    #[strum(serialize = ".meta/rulings.json")]
    Tree,
    #[strum(serialize = ".meta/agents/recall-rulings.json")]
    Sapling,
    #[strum(serialize = ".meta/reconcile.lock")]
    Reconcile,
}

impl Ground {
    pub fn new(
        variables: Variables,
        now: Wall,
        workspace: Option<&Given>,
        harness: Option<&Given>,
    ) -> Result<Ground, Failure> {
        let named = |variable: Variable| variables.variable(variable).map(|value| Place::new(Location::from(value)));
        let home = named(Variable::Home).ok_or(Failure::Homeless)?;
        let chosen = match (workspace, named(Variable::Pwd)) {
            (Some(given), here) => Ok(here.unwrap_or_else(|| Place::new(Location::default())).joined(given)),
            (None, Some(here)) => Ok(here),
            (None, None) => Err(Failure::Unwhere),
        }?;
        let root = chosen.normalised();
        let slug = root.at(|at| ProjectSlug::from(&at));
        Ok(Ground {
            transcripts: Root::of(&home.joined(&Given::told(&Spot::Project(&slug)))),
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
        self.variables.variable(Variable::Path).map(Location::from)
    }

    pub fn typed(&self, given: &Given, local: &Local) -> Option<Typed> {
        let file = self.resolved(given);
        let queue = local.queue.as_ref().map(|queue| self.resolved(queue));
        let specs = local.specs.as_ref().map(|specs| self.resolved(specs));
        let spec = specs.filter(|folder| file.parent().as_ref() == Some(folder) && file.format() == Some(Format::Toml));
        if file == self.kept(Kept::Local) {
            Some(Typed::Local)
        } else if queue.as_ref() == Some(&file) {
            Some(Typed::Queue)
        } else {
            spec.map(|_spec| Typed::Spec)
        }
    }

    pub fn listing(&self, transcripts: Transcripts) -> List {
        match transcripts {
            Transcripts::Workspace => List(self.transcripts.placed().file()),
            Transcripts::Every => List(self.home.joined(&Given::told(&Spot::Projects)).file()),
        }
    }

    pub fn subagents(entry: &File) -> Option<List> {
        entry.at(|at| {
            let folded = at.name(Naming::Extension).is_none();
            folded.then(|| List(Place::new(at).joined(&Given::told(&Spot::Subagents)).file()))
        })
    }

    pub fn transcript(&self, session: &SessionId) -> Place {
        self.transcripts.joined(&Given::told(&Spot::Transcript(session)))
    }

    pub fn homed(&self, homed: Homed) -> Place {
        match homed {
            Homed::Memory => self.transcripts.joined(&Given::told(&Spot::Memory)),
            Homed::Agent => self.home.joined(&Given::told(&Spot::LaunchAgent(Label::Reconcile))),
        }
    }

    pub fn kept(&self, kept: Kept) -> Place {
        self.workspace.joined(&Given::told(&kept))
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
        let written = Text::told(&self.expanded(merged.pull.as_ref()?)?);
        written.as_ref().parse::<Ordinal>().ignoring(Ignored::Unnumbered).map(PullNumber::new)
    }

    pub fn owned(&self, merged: &Merged) -> Option<Repository> {
        let written = Text::told(&self.expanded(merged.repository.as_ref()?)?);
        written.as_ref().parse::<Repository>().ignoring(Ignored::Unowned)
    }

    pub fn expanded(&self, target: &Target) -> Option<Given> {
        let written = target.resolved(|name| self.variables.variable(name).map(Text::told));
        written.map(|text| Given::new(Location::from(&text)))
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
