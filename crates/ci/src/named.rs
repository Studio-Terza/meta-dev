use console_ports::Argument;
use newtype_derive::{Deserialize, Display, Newtype, Serialize};

#[derive(Newtype, Deserialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct StageName(String);

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Program(String);

#[derive(Newtype, Serialize, Deserialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Word(String);

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Row(String);

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Filed(String);

impl From<&Argument> for Word {
    fn from(argument: &Argument) -> Word {
        Word(argument.to_string())
    }
}

impl From<&Argument> for StageName {
    fn from(argument: &Argument) -> StageName {
        StageName(argument.to_string())
    }
}

impl From<&Argument> for Program {
    fn from(argument: &Argument) -> Program {
        Program(argument.to_string())
    }
}
