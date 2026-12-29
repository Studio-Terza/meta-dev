mod lexeme;
mod reading;
mod spelled;
mod walk;

use std::str::FromStr;

use file_ports::Location;
use pipeline::{Stepping, Walk};

use crate::Whole;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Act {
    Unruled(Deletion),
    Interpreted(Interpreter),
    Edited { edit: Edit, directory: Directory },
    Merged(Merged),
    Pushed { directory: Directory },
    Branched { directory: Directory, branch: String },
    Named(Target),
    Ran(Ran),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Ran {
    program: String,
    spoken: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Merged {
    pull: Option<Target>,
    repository: Option<Target>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unreadable {
    span: String,
}

#[derive(strum::Display, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Deletion {
    #[strum(serialize = "rm")]
    Rm,
    #[strum(serialize = "rmdir")]
    Rmdir,
    #[strum(serialize = "find -delete")]
    FindDelete,
    #[strum(serialize = "cargo clean")]
    CargoClean,
    #[strum(serialize = "git clean")]
    GitClean,
}

#[derive(strum::Display, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Editor {
    #[strum(serialize = "sed -i")]
    Sed,
}

#[derive(strum::Display, strum::EnumString, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "lowercase")]
pub enum Interpreter {
    Python,
    Python3,
    Node,
    Ruby,
    Perl,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Edit {
    InPlace(Editor),
    Wrote(Target),
    Moved { sources: Vec<Target>, destination: Target },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    text: String,
    parts: Vec<Part>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Directory {
    #[default]
    Started,
    Changed(Vec<Target>),
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Part {
    Text(String),
    Variable(String),
    Opaque,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Changed {
    To(Target),
    Unknown,
}

#[derive(Clone, Debug, Default)]
struct Simple {
    words: Vec<Word>,
    written: Vec<Word>,
    scripts: Vec<Commands>,
}

#[derive(Clone, Debug, Default)]
struct Commands(Vec<Simple>);

#[derive(Clone, Debug, Default)]
struct Word {
    text: String,
    quoting: Quoting,
    expanding: Expanding,
    parts: Vec<Part>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reach {
    #[default]
    Plain,
    Compound,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Quoting {
    #[default]
    Plain,
    Quoted,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Expanding {
    #[default]
    Literal,
    Expanded,
}

impl Act {
    fn beneath(self, outer: &Directory) -> Act {
        let within = |inner| outer.clone().within(inner);
        match self {
            Act::Edited { edit, directory } => Act::Edited { edit, directory: within(directory) },
            Act::Pushed { directory } => Act::Pushed { directory: within(directory) },
            Act::Branched { directory, branch } => Act::Branched { directory: within(directory), branch },
            Act::Unruled(_) | Act::Interpreted(_) | Act::Merged(_) | Act::Named(_) | Act::Ran(_) => self,
        }
    }
}

impl Ran {
    #[must_use]
    pub fn program(&self) -> &str {
        &self.program
    }

    #[must_use]
    pub fn spoken(&self) -> &[String] {
        &self.spoken
    }
}

impl Merged {
    #[must_use]
    pub fn numbered<Number: FromStr>(&self, variable: impl Fn(&str) -> Option<String>) -> Option<Number> {
        Whole::spelled(&self.pull.as_ref()?.resolved(variable)?)
    }

    #[must_use]
    pub fn housed<Repository: FromStr>(&self, variable: impl Fn(&str) -> Option<String>) -> Option<Repository> {
        Whole::spelled(&self.repository.as_ref()?.resolved(variable)?)
    }
}

impl Unreadable {
    #[must_use]
    pub fn span(&self) -> &str {
        &self.span
    }
}

impl Target {
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    #[must_use]
    pub fn resolved(&self, variable: impl Fn(&str) -> Option<String>) -> Option<String> {
        self.parts
            .iter()
            .map(|part| match part {
                Part::Text(text) => Some(text.clone()),
                Part::Variable(name) => variable(name),
                Part::Opaque => None,
            })
            .collect()
    }
}

impl From<Target> for Changed {
    fn from(step: Target) -> Changed {
        if step.parts.contains(&Part::Opaque) { Changed::Unknown } else { Changed::To(step) }
    }
}

impl Directory {
    fn within(self, inner: Directory) -> Directory {
        match inner {
            Directory::Started => self,
            Directory::Changed(steps) => Walk::stepped(Stepped(self), steps.into_iter().map(Changed::To)).0,
            Directory::Unknown => Directory::Unknown,
        }
    }

    fn changed(self, changed: Changed) -> Directory {
        match (self, changed) {
            (_, Changed::To(step)) if Location::from(step.text.as_str()).absolute().is_some() => {
                Directory::Changed(vec![step])
            }
            (Directory::Started, Changed::To(step)) => Directory::Changed(vec![step]),
            (Directory::Changed(steps), Changed::To(step)) => {
                Directory::Changed(steps.into_iter().chain([step]).collect())
            }
            (Directory::Unknown, Changed::To(_)) | (_, Changed::Unknown) => Directory::Unknown,
        }
    }
}

#[derive(Debug)]
struct Stepped(Directory);

impl Stepping for Stepped {
    type Item = Changed;

    fn stepped(self, changed: Changed) -> Stepped {
        Stepped(self.0.changed(changed))
    }
}
