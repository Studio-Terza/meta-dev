use file_ports::Location;
use newtype_derive::Newtype;

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
pub struct Root(Location);
