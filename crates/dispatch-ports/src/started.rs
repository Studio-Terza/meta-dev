use std::num::{NonZeroU32, ParseIntError};

use json_derive::Foreign;
use json_ports::Grammar;
use newtype::Newtype;
use newtype_derive::{Display, Newtype, Serialize};

#[derive(Newtype, Display, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pid(NonZeroU32);

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Started {
    pid: Pid,
}

impl Started {
    #[must_use]
    pub fn pid(self) -> Pid {
        self.pid
    }
}

impl Grammar for Started {
    type Unread = ParseIntError;

    fn parsed(printed: &str) -> Result<Started, ParseIntError> {
        printed.parse().map(|pid| Started { pid: Pid::new(pid) })
    }
}
