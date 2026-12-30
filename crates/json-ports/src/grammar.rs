use std::str::FromStr;

use crate::provenance::{Foreign, Provenance};

pub trait Grammar: FromStr + Provenance<Origin = Foreign> {}

impl<Held: FromStr + Provenance<Origin = Foreign>> Grammar for Held {}

pub trait Listing {
    type Item: Provenance;
    type Unread;

    fn listed(text: &str) -> Result<Vec<Self::Item>, Self::Unread>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the text does not read as this grammar")]
pub struct Unread;
