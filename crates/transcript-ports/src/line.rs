use port_derive::Protocol;

use crate::{Fed, Record};

#[derive(Protocol, Clone, Debug, PartialEq, Eq)]
#[protocol(name = "claude-code-transcript")]
pub enum Line {
    Said(Record),
    Fed(Fed),
}
