mod lexeme;
mod reading;
mod spelled;
mod walk;

use std::fmt;

use file_ports::Location;
use json_ports::{Ours, Provenance};
use logos::Logos;
use pipeline::{Stepping, Walk};
use serde::{Serialize, Serializer};

use crate::Spelt;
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

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Ran {
    program: String,
    spoken: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Merged {
    pull: Option<Target>,
    repository: Option<Target>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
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

#[derive(Logos, strum::Display, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "lowercase")]
pub enum Interpreter {
    #[regex(r"([^/\x00]*/)*python")]
    Python,
    #[regex(r"([^/\x00]*/)*python3")]
    Python3,
    #[regex(r"([^/\x00]*/)*node")]
    Node,
    #[regex(r"([^/\x00]*/)*ruby")]
    Ruby,
    #[regex(r"([^/\x00]*/)*perl")]
    Perl,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assigned {
    name: String,
    parts: Vec<Part>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Assignments(Vec<Assigned>);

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

macro_rules! written_as_shown {
    ($($shown:ty),+) => {$(
        impl Provenance for $shown {
            type Origin = Ours;
        }

        impl Serialize for $shown {
            fn serialize<Leaving: Serializer>(&self, leaving: Leaving) -> Result<Leaving::Ok, Leaving::Error> {
                leaving.collect_str(self)
            }
        }
    )+};
}

written_as_shown!(Deletion, Editor, Interpreter, Ran, Target, Unreadable);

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
    pub fn program<Program: for<'text> Whole<'text>>(&self) -> Option<Program> {
        Program::of(&self.program)
    }

    #[must_use]
    pub fn verb<Verb: for<'text> Whole<'text>>(&self) -> Option<Verb> {
        Verb::of(&self.spoken.join(" ")).or_else(|| self.spoken.first().and_then(|verb| Verb::of(verb)))
    }

    #[must_use]
    pub fn shown(&self) -> Ran {
        Ran { program: self.program.clone(), spoken: self.spoken.iter().take(1).cloned().collect() }
    }

    #[must_use]
    pub fn unspoken(&self) -> Ran {
        Ran { program: self.program.clone(), spoken: Vec::new() }
    }
}

impl fmt::Display for Ran {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let verb = self.spoken.first().map_or_default(|verb| format!(" {verb}"));
        write!(formatter, "{}{verb}", self.program)
    }
}

impl Merged {
    #[must_use]
    pub fn numbered<Number: Spelt>(&self, known: &Assignments) -> Option<Number> {
        Number::spelled(&self.pull.as_ref()?.settled(&known.0)?.text)
    }

    #[must_use]
    pub fn housed<Repository: Spelt>(&self, known: &Assignments) -> Option<Repository> {
        Repository::spelled(&self.repository.as_ref()?.settled(&known.0)?.text)
    }
}

impl Assigned {
    #[must_use]
    pub fn new(name: String, value: String) -> Assigned {
        Assigned { name, parts: vec![Part::Text(value)] }
    }
}

impl FromIterator<Assigned> for Assignments {
    fn from_iter<Given: IntoIterator<Item = Assigned>>(given: Given) -> Assignments {
        Assignments(given.into_iter().collect())
    }
}

impl fmt::Display for Unreadable {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.span)
    }
}

impl Target {
    #[must_use]
    pub fn resolved(&self, known: &Assignments) -> Option<Location> {
        self.settled(&known.0).map(|settled| Location::from(settled.text))
    }

    fn settled(&self, assigned: &[Assigned]) -> Option<Target> {
        let parts = self.clone().known(assigned).parts;
        let texts = parts.iter().map(|part| match part {
            Part::Text(text) => Some(text.as_str()),
            Part::Variable(_) | Part::Opaque => None,
        });
        texts.collect::<Option<String>>().map(|text| Target { text, parts })
    }

    fn known(self, assigned: &[Assigned]) -> Target {
        let substitute = |part: &Part| match part {
            Part::Variable(name) => assigned
                .iter()
                .rev()
                .find(|earlier| earlier.name == *name)
                .map_or_else(|| vec![part.clone()], |earlier| earlier.parts.clone()),
            Part::Text(_) | Part::Opaque => vec![part.clone()],
        };
        Target { text: self.text, parts: self.parts.iter().flat_map(substitute).collect() }
    }
}

impl fmt::Display for Target {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.text)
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
