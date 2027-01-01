use std::str::FromStr;

use newtype_derive::{Display, Parsed, Serialize};
use store_derive::Column;

use crate::blank::Blank;

#[derive(Parsed, Column, Display, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SessionId(String);

impl FromStr for SessionId {
    type Err = Blank;

    fn from_str(text: &str) -> Result<SessionId, Blank> {
        text.chars().next().map(|_first| SessionId(text.to_owned())).ok_or(Blank)
    }
}
