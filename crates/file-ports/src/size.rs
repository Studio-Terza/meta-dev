use std::io::SeekFrom;

use invariants::Ignoring;

use crate::Bytes;
use crate::ignored::Ignored;

#[derive(serde::Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Size(u64);

impl Size {
    #[must_use]
    pub fn new(size: u64) -> Size {
        Size(size)
    }

    #[must_use]
    pub fn before(self, length: Size) -> Size {
        Size(self.0.saturating_sub(length.0))
    }
}

impl From<&Bytes> for Size {
    fn from(bytes: &Bytes) -> Size {
        Size(u64::try_from(bytes.as_ref().len()).ignoring(Ignored::BeyondRange).unwrap_or(u64::MAX))
    }
}

impl From<Size> for SeekFrom {
    fn from(size: Size) -> SeekFrom {
        SeekFrom::Start(size.0)
    }
}
