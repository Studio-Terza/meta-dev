use crate::Offset;
use newtype_derive::{Arbitrary, Display, Newtype};

#[derive(Newtype, Arbitrary, Display, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Cursor(Offset);

impl Cursor {
    pub fn at<Held>(self, built: impl FnOnce(Offset) -> Held) -> Held {
        built(self.0)
    }

    #[must_use]
    pub fn position(self) -> u64 {
        self.0.position()
    }

    #[must_use]
    pub fn advanced(self, consumed: usize) -> Option<Cursor> {
        self.0.advanced(consumed).map(Cursor)
    }
}
