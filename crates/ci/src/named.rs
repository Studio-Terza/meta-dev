use std::fmt;
use std::path::PathBuf;

use newtype::{Deserialize, Display, Newtype};

#[derive(Newtype, Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct File(PathBuf);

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
}

impl fmt::Display for File {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0.display())
    }
}
