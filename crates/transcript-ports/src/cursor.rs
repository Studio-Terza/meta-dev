use file_ports::Size;
use newtype_derive::{Display, Newtype};
use number_ports::Count;

use crate::Offset;

#[derive(Newtype, Display, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cursor(Offset);

impl Cursor {
    pub fn at<Held>(self, built: impl FnOnce(Offset) -> Held) -> Held {
        built(self.0)
    }

    #[must_use]
    pub(crate) fn advanced(self, consumed: Count) -> Cursor {
        Cursor(self.0.advanced(consumed))
    }
}

impl From<Cursor> for Size {
    fn from(cursor: Cursor) -> Size {
        Size::from(cursor.0)
    }
}
