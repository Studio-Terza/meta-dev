use std::time::SystemTime;

use crate::Bytes;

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
    pub const fn dated(self, stamp: Stamp) -> SystemTime {
        match stamp {
            Stamp::Born => self.born,
            Stamp::Touched => self.touched,
        }
    }
}
