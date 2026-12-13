use std::io::SeekFrom;

use invariants::Ignoring;

use crate::Bytes;
use crate::ignored::Ignored;

pipeline::measured! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct Size(u64);
}

impl Size {
    #[must_use]
    pub fn new(size: u64) -> Size {
        Size(size)
    }

    #[must_use]
    pub fn sought(self) -> SeekFrom {
        SeekFrom::Start(self.0)
    }

    #[must_use]
    pub fn before(self, length: Size) -> Size {
        Size(self.0.saturating_sub(length.0))
    }
}

impl From<&Bytes> for Size {
    fn from(bytes: &Bytes) -> Size {
        Size(u64::try_from(bytes.read().len()).ignoring(Ignored::BeyondRange).unwrap_or(u64::MAX))
    }
}
