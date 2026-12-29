use std::str::FromStr;

use console_ports::Argument;
use grammar::Whole;
use newtype_derive::{Deserialize, Display, Newtype, Serialize};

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

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Filed(String);

impl From<&Argument> for Word {
    fn from(argument: &Argument) -> Word {
        Word(argument.as_os_str().to_string_lossy().into_owned())
    }
}

impl From<&Argument> for StageName {
    fn from(argument: &Argument) -> StageName {
        StageName(Word::from(argument).0)
    }
}

impl From<&Argument> for Program {
    fn from(argument: &Argument) -> Program {
        Program(Word::from(argument).0)
    }
}

impl Word {
    pub(crate) fn spelled<Spelled: FromStr>(argument: &Argument) -> Option<Spelled> {
        argument.as_os_str().to_str().and_then(Whole::spelled)
    }
}
