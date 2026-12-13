use newtype::{Checked, Passed};
use newtype_derive::{Arbitrary, CheckedDeserialize, Display, Newtype};

use crate::blank::Blank;

#[derive(Newtype, Arbitrary, Display, CheckedDeserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[newtype(checked)]
pub struct Kind(String);

impl Checked for Kind {
    type Error = Blank;

    fn checked(text: &Self::Inner) -> Result<Passed, Blank> {
        text.chars().next().map(|_first| Passed).ok_or(Blank)
    }
}
