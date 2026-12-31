use port_derive::Protocol;

use crate::{Fed, Record};

#[derive(Protocol, Clone, Debug, PartialEq, Eq)]
pub enum Line {
    Said(Record),
    Fed(Fed),
}
