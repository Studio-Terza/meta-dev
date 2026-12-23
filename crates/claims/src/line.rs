use newtype_derive::{Deserialize, Display, Newtype, Serialize};
use number_ports::Ordinal;

#[derive(Newtype, Display, Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Line(Ordinal);
