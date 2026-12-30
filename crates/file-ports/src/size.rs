use std::fmt;
use std::io::SeekFrom;

use json_ports::{Ours, Provenance};
use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[serde(transparent)]
pub struct Size(u64);

impl Size {
    #[must_use]
    pub fn new(size: u64) -> Size {
        Size(size)
    }

    #[must_use]
    pub fn past(self, other: Size) -> Size {
        Size(self.0.saturating_add(other.0))
    }

    pub(crate) fn less(self, other: Size) -> Size {
        Size(self.0.saturating_sub(other.0))
    }
}

impl Provenance for Size {
    type Origin = Ours;
}

impl fmt::Display for Size {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(formatter)
    }
}

impl From<Size> for SeekFrom {
    fn from(size: Size) -> SeekFrom {
        SeekFrom::Start(size.0)
    }
}
