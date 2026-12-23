mod lexeme;
mod reading;
mod spelled;
mod walk;

use std::str::FromStr;

use file_ports::{Joint, Location, Rooting, Text};
use invariants::Ignoring;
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
    pub directory: Directory,
    pub branch: Text,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Ran {
    pub program: Text,
    pub verb: Option<Text>,
    pub object: Option<Text>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Merged {
    pub pull: Option<Target>,
    pub repository: Option<Target>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pushed {
    directory: Directory,
}

#[derive(derive_more::Display, Clone, Debug, PartialEq, Eq)]
pub struct Unreadable {
    span: Text,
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

#[derive(derive_more::Display, Clone, Debug, PartialEq, Eq)]
#[display("{text}")]
pub struct Target {
    text: Text,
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
    Text(Text),
    Variable(Text),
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
    text: Text,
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
    pub fn said<Held>(&self, built: impl FnOnce(&Text) -> Held) -> Held {
        built(&Joint::Words.joining([&self.program].into_iter().chain(&self.verb)))
    }

    #[must_use]
    pub fn verbed<Verb: FromStr>(&self) -> Option<Verb> {
        let read = |spoken: &Text| Verb::from_str(spoken.as_ref()).ignoring(Unlexed::NotThisGrammar);
        let whole = Joint::Words.joining(self.verb.iter().chain(&self.object));
        read(&whole).or_else(|| self.verb.as_ref().and_then(read))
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
    fn beneath(self, outer: &Directory) -> Branched {
        Branched { directory: outer.clone().within(self.directory), branch: self.branch }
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
    pub fn resolved(&self, variable: impl Fn(&Text) -> Option<Text>) -> Option<Text> {
        let read = self.parts.iter().map(|part| match part {
            Part::Text(text) => Some(text.clone()),
            Part::Variable(name) => variable(name),
            Part::Opaque => None,
        });
        read.collect::<Option<Vec<Text>>>().map(|parts| Joint::Run.joining(parts))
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
            (_, Changed::To(step)) if Location::from(&step.text).rooting() == Rooting::Absolute => {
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
