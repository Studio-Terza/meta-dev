use invariants::Ignoring;

use crate::provenance::{Foreign, Provenance};

invariants::ignored! {
    enum Unparsed {
        Read => "a caller that reads wants the value or its absence; parsed keeps the reason for one that needs it",
    }
}

pub trait Grammar: Sized + Provenance<Origin = Foreign> {
    type Unread;

    fn parsed(text: &str) -> Result<Self, Self::Unread>;

    #[must_use]
    fn read(text: &str) -> Option<Self> {
        Self::parsed(text).ignoring(Unparsed::Read)
    }
}

pub trait Listing: Provenance<Origin = Foreign> {
    type Item;

    type Unread;

    fn listed(text: &str) -> Result<Vec<Self::Item>, Self::Unread>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the text does not read as this grammar")]
pub struct Unread;
