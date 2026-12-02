use file_ports::Location;
use newtype::Newtype;

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
pub struct Root(Location);
