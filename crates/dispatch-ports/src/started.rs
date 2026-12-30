use std::num::{NonZeroU32, ParseIntError};
use std::process::Child;
use std::str::FromStr;
use std::{fmt, io};

use json_derive::Foreign;
use newtype::Newtype;
use newtype_derive::{Display, Newtype, Serialize};

use crate::DispatchFailure;

#[derive(Newtype, Display, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pid(NonZeroU32);

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Started {
    pid: Pid,
}

impl TryFrom<&Child> for Pid {
    type Error = DispatchFailure;

    fn try_from(child: &Child) -> Result<Pid, DispatchFailure> {
        let id = NonZeroU32::try_from(child.id());
        id.map(Pid).map_err(|zero| DispatchFailure::Spawn(io::Error::other(zero)))
    }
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
