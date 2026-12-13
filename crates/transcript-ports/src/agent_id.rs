use newtype::{Checked, Passed};
use newtype_derive::{CheckedDeserialize, Display, Newtype};

use crate::blank::Blank;

#[derive(Newtype, Display, CheckedDeserialize, Clone, Debug, PartialEq, Eq)]
#[newtype(checked)]
pub struct AgentId(String);

impl Checked for AgentId {
    type Error = Blank;

    fn checked(text: &Self::Inner) -> Result<Passed, Blank> {
        text.chars().next().map(|_first| Passed).ok_or(Blank)
    }
}
