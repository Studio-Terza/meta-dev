use file_ports::Text;
use invariants::Ignoring;

use crate::provenance::{Foreign, Provenance};

#[derive(thiserror::Error, Debug)]
enum Unparsed {
    #[error("a caller that reads wants the value or its absence; parsed keeps the reason for one that needs it")]
    Read,
}

pub trait Grammar: Sized + Provenance<Origin = Foreign> {
    type Unread;

    fn parsed(text: &Text) -> Result<Self, Self::Unread>;

    #[must_use]
    fn read(text: &Text) -> Option<Self> {
        Self::parsed(text).ignoring(Unparsed::Read)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the text does not read as this grammar")]
pub struct Unread;
