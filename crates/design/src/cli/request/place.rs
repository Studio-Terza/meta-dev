use std::fmt;

use design_ports::Label;
use file_ports::{Location, Naming, Renaming, Rooting, Text};
use gh_ports::CommitSha;
use id_ports::Uid;
use invariants::Ignoring;
use machine::File;
use newtype_derive::{Deserialize, Display, Newtype, Serialize};
use transcript_ports::{ProjectSlug, SessionId};

use super::ignored::Ignored;

#[derive(Newtype, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Place(Location);

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Given(Location);

#[derive(strum::Display, strum::EnumString, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Format {
    #[strum(serialize = "toml")]
    Toml,
    #[strum(serialize = "md")]
    Markdown,
    #[strum(serialize = "output")]
    Output,
    #[strum(serialize = "jsonl")]
    Transcript,
}

#[derive(derive_more::Display, Clone, Copy, Debug)]
pub enum Spot<'named> {
    #[display(".claude/projects")]
    Projects,
    #[display(".claude/projects/{_0}")]
    Project(&'named ProjectSlug),
    #[display("{_0}.jsonl")]
    Transcript(&'named SessionId),
    #[display("memory")]
    Memory,
    #[display("MEMORY.md")]
    Index,
    #[display("subagents")]
    Subagents,
    #[display("tasks")]
    Tasks,
    #[display("Library/LaunchAgents/{_0}.plist")]
    LaunchAgent(Label),
    #[display("/private/tmp/claude-{_0}")]
    Harness(Uid),
    #[display(".git")]
    Repository,
    #[display("install-{_0}")]
    Install(CommitSha),
    #[display("crates/lint")]
    Installed,
    #[display("crates/design/recall.toml")]
    Recall,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Root(Location);

impl Root {
    #[must_use]
    pub fn of(place: &Place) -> Root {
        Root(place.0.clone())
    }

    #[must_use]
    pub fn placed(&self) -> Place {
        Place(self.0.clone())
    }

    #[must_use]
    pub fn joined(&self, below: &Given) -> Place {
        Place(self.0.join(&below.0))
    }
}

impl Place {
    #[must_use]
    pub fn joined(&self, below: &Given) -> Place {
        Place(self.0.join(&below.0))
    }

    #[must_use]
    pub fn normalised(&self) -> Place {
        Place(self.0.normalized())
    }

    #[must_use]
    pub fn rendered(&self, home: &Place) -> Given {
        Given(self.0.strip_prefix(&home.0).ignoring(Ignored::Outside).unwrap_or_else(|| self.0.clone()))
    }

    #[must_use]
    pub fn named(&self, naming: Naming) -> Option<Given> {
        self.0.name(naming).map(Given)
    }

    #[must_use]
    pub fn format(&self) -> Option<Format> {
        let extension = Text::told(&self.0.name(Naming::Extension)?);
        extension.as_ref().parse().ignoring(Ignored::Unformatted)
    }

    #[must_use]
    pub fn parent(&self) -> Option<Place> {
        self.0.parent().map(Place)
    }
}

impl Place {
    pub fn at<Held>(&self, built: impl FnOnce(Location) -> Held) -> Held {
        built(self.0.clone())
    }

    #[must_use]
    pub fn file(&self) -> File {
        File::new(self.0.clone())
    }

    #[must_use]
    pub fn ancestors(&self) -> Vec<Place> {
        self.0.ancestors().map(Place).collect()
    }
}

impl Given {
    #[must_use]
    pub fn told(spelled: &impl fmt::Display) -> Given {
        Given(Location::from(&Text::told(spelled)))
    }

    pub fn at<Held>(&self, built: impl FnOnce(Location) -> Held) -> Held {
        built(self.0.clone())
    }

    #[must_use]
    pub fn inside(&self, path: &Location) -> Option<Given> {
        path.strip_prefix(&self.0).ignoring(Ignored::Outside).map(Given)
    }

    #[must_use]
    pub fn absolute(&self) -> Option<Place> {
        match self.0.rooting() {
            Rooting::Absolute => Some(Place(self.0.clone())),
            Rooting::Relative => None,
        }
    }

    #[must_use]
    pub fn spec(&self, project: &impl fmt::Display) -> Given {
        Given(self.0.join(&Text::told(project)).renamed(&Renaming::Extension(Text::told(&Format::Toml))))
    }
}
