use console_ports::Argument;
use file_ports::Location;
use newtype_derive::{Deserialize, Display, Newtype, Serialize};

#[derive(Newtype, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct File(Location);

#[derive(Newtype, Deserialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct StageName(String);

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Program(String);

#[derive(Newtype, Serialize, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Word(String);

#[derive(Newtype, Serialize, Display, Clone, Copy, Debug)]
pub(crate) struct Count(usize);

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Row(String);

impl From<&Argument> for File {
    fn from(argument: &Argument) -> File {
        File(Location::new(argument.as_os_str()))
    }
}

impl File {
    pub(crate) fn joined(&self, below: &File) -> File {
        File(self.0.join(&below.0))
    }

    pub(crate) fn asked(&self) -> machine::File {
        machine::File::new(self.0.clone())
    }
}
