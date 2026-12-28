use std::num::{NonZeroU32, NonZeroU64};

use newtype::Checked;
use newtype_derive::{CheckedDeserialize, Deserialize, Display, Newtype, Serialize};

#[derive(Newtype, Display, Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PullNumber(NonZeroU32);

#[derive(Newtype, Display, Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RunId(NonZeroU64);

#[derive(Newtype, Display, CheckedDeserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[newtype(checked)]
pub struct CheckName(String);

#[derive(Debug, thiserror::Error)]
#[error("a check name is blank or holds a control character")]
pub struct Unnamed;

impl Checked for CheckName {
    type Error = Unnamed;

    fn checked(text: &String) -> Result<&String, Unnamed> {
        let named = text.chars().next().is_some() && text.chars().all(|letter| !letter.is_control());
        named.then_some(text).ok_or(Unnamed)
    }
}
