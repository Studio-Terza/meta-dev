use std::time::{Duration, SystemTime};

use invariants::Ignoring;

use crate::Bytes;
use crate::ignored::Ignored;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trailing {
    pub bytes: Bytes,
    pub stamps: Stamps,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stamp {
    Born,
    Touched,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamps {
    born: SystemTime,
    touched: SystemTime,
}

impl Stamps {
    #[must_use]
    pub fn new(born: SystemTime, touched: SystemTime) -> Stamps {
        Stamps { born, touched }
    }

    #[must_use]
    pub fn since(self, stamp: Stamp, now: SystemTime) -> Duration {
        let dated = match stamp {
            Stamp::Born => self.born,
            Stamp::Touched => self.touched,
        };
        now.duration_since(dated).ignoring(Ignored::Reversed).unwrap_or_default()
    }
}
