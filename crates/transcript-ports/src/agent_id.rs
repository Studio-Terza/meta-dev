use newtype::Checked;
use newtype_derive::{CheckedDeserialize, Display, Newtype};

use crate::blank::Blank;

#[derive(Newtype, Display, CheckedDeserialize, Clone, Debug, PartialEq, Eq)]
#[newtype(checked)]
pub struct AgentId(String);

impl Checked for AgentId {
    type Error = Blank;

    fn checked(text: &Self::Inner) -> Result<&Self::Inner, Blank> {
        text.chars().next().map(|_first| text).ok_or(Blank)
    }
}
