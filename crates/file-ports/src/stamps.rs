use std::time::SystemTime;

use crate::Bytes;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trailing {
    pub bytes: Bytes,
    pub stamps: Stamps,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Moment(SystemTime);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamps {
    pub born: Moment,
    pub touched: Moment,
}

impl From<SystemTime> for Moment {
    fn from(time: SystemTime) -> Moment {
        Moment(time)
    }
}

impl From<Moment> for SystemTime {
    fn from(moment: Moment) -> SystemTime {
        moment.0
    }
}
