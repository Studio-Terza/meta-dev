use file_ports::Text;
use newtype_derive::{Deserialize, Display, Newtype, Serialize};

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Named(Text);

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Behaviour(Text);
