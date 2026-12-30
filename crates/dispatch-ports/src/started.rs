use std::fmt;
use std::num::{NonZeroU32, ParseIntError};
use std::str::FromStr;

use json_derive::Foreign;
use newtype::Newtype;
use newtype_derive::{Display, Newtype, Serialize};

#[derive(Newtype, Display, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pid(NonZeroU32);

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Started {
    pid: Pid,
}

impl fmt::Display for Started {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.pid, formatter)
    }
}

impl FromStr for Started {
    type Err = ParseIntError;

    fn from_str(printed: &str) -> Result<Started, ParseIntError> {
        printed.parse().map(|pid| Started { pid: Pid::new(pid) })
    }
}
