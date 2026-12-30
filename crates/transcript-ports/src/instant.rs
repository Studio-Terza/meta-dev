use std::str::FromStr;

use newtype_derive::{Arbitrary, Display, Parsed, Serialize};
use store_derive::Column;

use crate::blank::Blank;

#[derive(Parsed, Arbitrary, Column, Display, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[newtype(checked)]
pub struct Instant(String);

impl FromStr for Instant {
    type Err = Blank;

    fn from_str(text: &str) -> Result<Instant, Blank> {
        text.chars().next().map(|_first| Instant(text.to_owned())).ok_or(Blank)
    }
}
