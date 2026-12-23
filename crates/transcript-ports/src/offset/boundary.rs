use file_ports::Size;
use newtype::{Checked, Passed, Wrapping};
use newtype_derive::{Display, Newtype};
use number_ports::Count;

#[derive(Newtype, Display, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[newtype(checked)]
pub struct Offset(i64);

#[derive(Debug, thiserror::Error)]
#[error("an offset into a file is never negative, not {0}")]
pub struct Negative(i64);

impl Checked for Offset {
    type Error = Negative;

    fn checked(inner: &Self::Inner) -> Result<Passed, Negative> {
        u64::try_from(*inner).map(|_unsigned| Passed).map_err(|_signed| Negative(*inner))
    }
}

impl Offset {
    #[must_use]
    pub fn advanced(self, consumed: Count) -> Offset {
        match i64::try_from(consumed.taken()) {
            Ok(counted) => Offset(self.0.saturating_add(counted)),
            Err(_beyond) => Offset(i64::MAX),
        }
    }
}

impl From<Offset> for Size {
    fn from(offset: Offset) -> Size {
        Size::new(offset.0.unsigned_abs())
    }
}
