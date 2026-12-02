use newtype::{Deserialize, Display, Newtype};

#[derive(Newtype, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ShellLine(String);

#[derive(Newtype, Display, Clone, Debug, Default, PartialEq, Eq)]
pub struct Title(String);

#[derive(Newtype, Display, Clone, Debug, Default, PartialEq, Eq)]
pub struct Line(String);
