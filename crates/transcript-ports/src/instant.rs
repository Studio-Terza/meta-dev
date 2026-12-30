use newtype::Checked;
use newtype_derive::{Arbitrary, CheckedDeserialize, Display, Newtype, Serialize};
use store_derive::Column;

use crate::blank::Blank;

#[derive(
    Newtype, Arbitrary, Column, Display, CheckedDeserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord,
)]
#[newtype(checked)]
pub struct Instant(String);

impl Checked for Instant {
    type Error = Blank;

    fn checked(text: &String) -> Result<&String, Blank> {
        text.chars().next().map(|_first| text).ok_or(Blank)
    }
}
