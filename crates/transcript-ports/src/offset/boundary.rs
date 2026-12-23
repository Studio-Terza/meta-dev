use newtype::{Checked, Passed};
use newtype_derive::{Arbitrary, Display, Newtype};

#[derive(Newtype, Arbitrary, Display, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[newtype(checked, strategy = 0..=i64::MAX)]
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
    pub fn advanced(self, consumed: usize) -> Offset {
        match i64::try_from(consumed) {
            Ok(counted) => Offset(self.0.saturating_add(counted)),
            Err(_beyond) => Offset(i64::MAX),
        }
    }

    #[must_use]
    pub fn position(self) -> u64 {
        self.0.unsigned_abs()
    }
}
