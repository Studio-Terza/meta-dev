use newtype::{Deserialize, Newtype};

#[derive(Newtype, Deserialize, Clone, Debug, Default, PartialEq, Eq)]
pub struct ShellLine(String);
