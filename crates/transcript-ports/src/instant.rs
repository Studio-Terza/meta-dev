use newtype::Checked;
use newtype_derive::{Arbitrary, CheckedDeserialize, Display, Newtype, Serialize};

use crate::blank::Blank;

#[derive(Newtype, Arbitrary, Display, CheckedDeserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[newtype(checked)]
pub struct Instant(String);

impl Instant {
    pub fn said<'held, Held>(&'held self, built: impl FnOnce(&'held str) -> Held) -> Held {
        built(&self.0)
    }
}

impl Checked for Instant {
    type Error = Blank;

    fn checked(text: &Self::Inner) -> Result<&Self::Inner, Blank> {
        text.chars().next().map(|_first| text).ok_or(Blank)
    }
}
