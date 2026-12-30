use std::io::SeekFrom;
use std::num::TryFromIntError;

pipeline::measured! {
    #[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct Size(u64);
}

impl Size {
    #[must_use]
    pub fn new(size: u64) -> Size {
        Size(size)
    }

    pub(crate) fn less(self, other: Size) -> Size {
        Size(self.0.saturating_sub(other.0))
    }
}

impl TryFrom<Size> for i64 {
    type Error = TryFromIntError;

    fn try_from(size: Size) -> Result<i64, TryFromIntError> {
        i64::try_from(size.0)
    }
}

impl From<Size> for SeekFrom {
    fn from(size: Size) -> SeekFrom {
        SeekFrom::Start(size.0)
    }
}
