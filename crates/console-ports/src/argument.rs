use std::ffi::{OsStr, OsString};

use file_ports::Location;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Argument(OsString);

impl Argument {
    #[must_use]
    pub fn new(spoken: OsString) -> Argument {
        Argument(spoken)
    }

    #[must_use]
    pub fn as_os_str(&self) -> &OsStr {
        &self.0
    }
}

impl From<&Argument> for Location {
    fn from(argument: &Argument) -> Location {
        Location::new(argument.as_os_str())
    }
}
