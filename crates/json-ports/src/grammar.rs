use std::str::FromStr;

use crate::provenance::{Foreign, Provenance};

pub trait Grammar: FromStr + Provenance<Origin = Foreign> {}

impl<Held: FromStr + Provenance<Origin = Foreign>> Grammar for Held {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
#[error("the text does not read as this grammar")]
pub struct Unread;
