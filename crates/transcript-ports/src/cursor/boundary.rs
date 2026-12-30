use file_ports::Size;
use invariants::Ignoring;
use newtype::Checked;
use newtype_derive::{Arbitrary, Display, Newtype, Serialize};
use store_derive::Column;

use super::ignored::Ignored;

#[derive(
    Newtype, Arbitrary, Column, Display, Serialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord,
)]
#[newtype(checked, strategy = 0..=i64::MAX)]
pub struct Cursor(i64);

#[derive(Debug, thiserror::Error)]
#[error("an offset into a file is never negative, not {0}")]
pub struct Negative(i64);

impl Checked for Cursor {
    type Error = Negative;

    fn checked(inner: &i64) -> Result<&i64, Negative> {
        u64::try_from(*inner).map(|_unsigned| inner).map_err(|_signed| Negative(*inner))
    }
}

impl Cursor {
    #[must_use]
    pub fn advanced(self, consumed: Size) -> Option<Cursor> {
        i64::try_from(consumed)
            .ignoring(Ignored::BeyondRange)
            .and_then(|counted| self.0.checked_add(counted))
            .map(Cursor)
    }

    #[must_use]
    pub fn position(self) -> Size {
        Size::new(self.0.unsigned_abs())
    }
}
