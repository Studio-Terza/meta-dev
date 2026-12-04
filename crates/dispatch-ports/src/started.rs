use std::num::{NonZeroU32, ParseIntError};

use newtype::{Display, Newtype, Serialize};

use crate::{Heard, Printed};

#[derive(Newtype, Display, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pid(NonZeroU32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Started {
    pid: Pid,
}

impl Started {
    #[must_use]
    pub fn pid(self) -> Pid {
        self.pid
    }
}

impl Heard for Started {
    type Unheard = ParseIntError;

    fn heard(printed: &Printed) -> Result<Started, ParseIntError> {
        printed.read().parse().map(|pid| Started { pid: Pid::new(pid) })
    }
}
