use newtype::{Checked, Passed};
use newtype_derive::{Arbitrary, CheckedDeserialize, Display, Newtype};

use crate::blank::Blank;

#[derive(Newtype, Arbitrary, Display, CheckedDeserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[newtype(checked)]
pub struct TaskId(String);

impl Checked for TaskId {
    type Error = Blank;

    fn checked(text: &Self::Inner) -> Result<Passed, Blank> {
        text.chars().next().map(|_first| Passed).ok_or(Blank)
    }
}

impl AsRef<str> for TaskId {
    fn as_ref(&self) -> &str {
        &self.0
    }
}
