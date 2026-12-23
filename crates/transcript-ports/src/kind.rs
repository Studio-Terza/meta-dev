use file_ports::Text;
use newtype::{Checked, Passed};
use newtype_derive::{CheckedDeserialize, Display, Newtype};

use crate::blank::Blank;

#[derive(Newtype, Display, CheckedDeserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[newtype(checked)]
pub struct Kind(Text);

impl Checked for Kind {
    type Error = Blank;

    fn checked(text: &Text) -> Result<Passed, Blank> {
        Blank::none(text)
    }
}
