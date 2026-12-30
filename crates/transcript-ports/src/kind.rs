use std::str::FromStr;

use newtype_derive::{Arbitrary, Display, Parsed};

use crate::blank::Blank;

#[derive(json_derive::Foreign, Parsed, Arbitrary, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[newtype(checked)]
pub struct Kind(String);

impl FromStr for Kind {
    type Err = Blank;

    fn from_str(text: &str) -> Result<Kind, Blank> {
        text.chars().next().map(|_first| Kind(text.to_owned())).ok_or(Blank)
    }
}
