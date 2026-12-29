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
