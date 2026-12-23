use file_ports::Text;
use newtype::{Checked, Passed};
use newtype_derive::{CheckedDeserialize, Display, Newtype, Serialize};

use crate::blank::Blank;

#[derive(Newtype, Display, CheckedDeserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[newtype(checked)]
pub struct Instant(Text);

impl Instant {
    pub fn said<Held>(&self, built: impl FnOnce(&Text) -> Held) -> Held {
        built(&self.0)
    }
}

impl Checked for Instant {
    type Error = Blank;

    fn checked(text: &Text) -> Result<Passed, Blank> {
        Blank::none(text)
    }
}
