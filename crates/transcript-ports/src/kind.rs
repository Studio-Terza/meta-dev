use file_ports::Text;
use newtype::Checked;
use newtype_derive::{CheckedDeserialize, Display, Newtype};

use crate::blank::Blank;

#[derive(Newtype, Display, CheckedDeserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[newtype(checked)]
pub struct Kind(Text);

#[derive(strum::Display, Clone, Copy, Debug)]
#[strum(serialize_all = "snake_case")]
pub(crate) enum Lost {
    Unreadable,
}

impl From<Lost> for Kind {
    fn from(lost: Lost) -> Kind {
        Kind(Text::told(&lost))
    }
}

impl Checked for Kind {
    type Error = Blank;

    fn checked(text: Text) -> Result<Kind, Blank> {
        Blank::unless(text, Kind)
    }
}
