mod lexeme;
mod reading;
mod spelled;
mod walk;

use std::str::FromStr;

use file_ports::Location;
use invariants::Ignoring;
use newtype::{Display, Newtype};
use pipeline::{Stepping, Walk};

use crate::Unlexed;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Plain {
    unruled: Vec<Deletion>,
    interpreted: Vec<Interpreter>,
    edits: Vec<Edited>,
    merges: Vec<Merged>,
    pushes: Vec<Pushed>,
    branched: Vec<Branched>,
    named: Vec<Target>,
    ran: Vec<Ran>,
    ended: Directory,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Branched {
    directory: Directory,
    branch: String,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Ran {
    program: String,
    spoken: Vec<String>,
}

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Spoken(String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Merged {
    pub pull: Option<Target>,
    pub repository: Option<Target>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pushed {
    directory: Directory,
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edited {
    edit: Edit,
    directory: Directory,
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
    scripts: Vec<Vec<Simple>>,
}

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

impl Plain {
    #[must_use]
    pub fn unruled(&self) -> &[Deletion] {
        &self.unruled
    }

    #[must_use]
    pub fn interpreted(&self) -> &[Interpreter] {
        &self.interpreted
    }

    #[must_use]
    pub fn edits(&self) -> &[Edited] {
        &self.edits
    }

    #[must_use]
    pub fn merges(&self) -> &[Merged] {
        &self.merges
    }

    #[must_use]
    pub fn pushes(&self) -> &[Pushed] {
        &self.pushes
    }

    #[must_use]
    pub fn branched(&self) -> &[Branched] {
        &self.branched
    }

    pub fn ending<Held>(&self, built: impl FnOnce(&Directory) -> Held) -> Held {
        built(&self.ended)
    }

    #[must_use]
    pub fn named(&self) -> &[Target] {
        &self.named
    }

    #[must_use]
    pub fn ran(&self) -> &[Ran] {
        &self.ran
    }
}

impl Ran {
    #[must_use]
    pub fn program(&self) -> &str {
        &self.program
    }

    #[must_use]
    pub fn shown(&self) -> Spoken {
        let said = self.spoken.first().map_or_else(|| self.program.clone(), |verb| format!("{} {verb}", self.program));
        Spoken(said)
    }

    #[must_use]
    pub fn verbed<Verb: FromStr>(&self) -> Option<Verb> {
        let both = Verb::from_str(&self.spoken.join(" ")).ignoring(Unlexed::NotThisGrammar);
        both.or_else(|| self.spoken.first().and_then(|verb| Verb::from_str(verb).ignoring(Unlexed::NotThisGrammar)))
    }
}

impl Pushed {
    pub fn made<Held>(&self, built: impl FnOnce(&Directory) -> Held) -> Held {
        built(&self.directory)
    }

    fn beneath(self, outer: &Directory) -> Pushed {
        Pushed { directory: outer.clone().within(self.directory) }
    }
}

impl Branched {
    pub fn made<Held>(&self, built: impl FnOnce(&Directory) -> Held) -> Held {
        built(&self.directory)
    }

    #[must_use]
    pub fn branch(&self) -> &str {
        &self.branch
    }

    fn beneath(self, outer: &Directory) -> Branched {
        Branched { directory: outer.clone().within(self.directory), branch: self.branch }
    }
}

impl Unreadable {
    #[must_use]
    pub fn span(&self) -> &str {
        &self.span
    }
}

impl Edited {
    pub fn made<Held>(&self, built: impl FnOnce(&Edit, &Directory) -> Held) -> Held {
        built(&self.edit, &self.directory)
    }

    fn beneath(self, outer: &Directory) -> Edited {
        Edited { edit: self.edit, directory: outer.clone().within(self.directory) }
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

    fn opaque(&self) -> Option<&Part> {
        self.parts.iter().find(|part| **part == Part::Opaque)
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
