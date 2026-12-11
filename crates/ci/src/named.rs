use console_ports::Shown;
use file_ports::Location;
use newtype::{Deserialize, Display, Newtype};

#[derive(Newtype, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct File(Location);

#[derive(Newtype, Deserialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct StageName(String);

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Program(String);

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Word(String);

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Row(String);

impl File {
    pub(crate) fn joined(&self, below: &File) -> File {
        File(self.0.join(&below.0))
    }

    pub(crate) fn asked(&self) -> machine::File {
        machine::File::new(self.0.clone())
    }

    pub(crate) fn under(&self, root: &Location) -> Option<&File> {
        self.0.under(root).map(|_under| self)
    }

    pub(crate) fn shown(&self) -> Shown {
        Shown::said(self.0.display())
    }
}

impl Program {
    pub(crate) fn said(&self) -> machine::Program {
        machine::Program::new(self.0.clone())
    }
}

impl Word {
    pub(crate) fn said(&self) -> machine::Word {
        machine::Word::new(self.0.clone())
    }
}
