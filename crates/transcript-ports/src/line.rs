use crate::{Fed, Record};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Line {
    Said(Record),
    Fed(Fed),
}
