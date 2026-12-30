use std::num::NonZeroU64;
use std::str::FromStr;

use newtype_derive::{Deserialize, Display, Newtype, Parsed, Serialize};

pub use cites::PullNumber;

#[derive(Newtype, Display, Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RunId(NonZeroU64);

#[derive(Parsed, Display, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CheckName(String);

#[derive(Debug, thiserror::Error)]
#[error("a check name is blank or holds a control character")]
pub struct Unnamed;

impl FromStr for CheckName {
    type Err = Unnamed;

    fn from_str(text: &str) -> Result<CheckName, Unnamed> {
        let named = text.chars().next().is_some() && text.chars().all(|letter| !letter.is_control());
        named.then(|| CheckName(text.to_owned())).ok_or(Unnamed)
    }
}
