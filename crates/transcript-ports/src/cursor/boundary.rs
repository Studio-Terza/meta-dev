use file_ports::Size;
use invariants::Ignoring;
use newtype_derive::{Arbitrary, Deserialize, Display, Newtype, Serialize};
use store_derive::Column;

use super::ignored::Ignored;

#[derive(
    Newtype,
    Arbitrary,
    Column,
    Display,
    Serialize,
    Deserialize,
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
)]
pub struct Cursor(u32);

impl Cursor {
    #[must_use]
    pub fn advanced(self, consumed: Size) -> Option<Cursor> {
        i64::try_from(consumed)
            .and_then(u32::try_from)
            .ignoring(Ignored::BeyondRange)
            .and_then(|counted| self.0.checked_add(counted))
            .map(Cursor)
    }

    #[must_use]
    pub fn position(self) -> Size {
        Size::new(u64::from(self.0))
    }
}
