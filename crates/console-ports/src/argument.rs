use std::ffi::OsString;
use std::str::FromStr;

use file_ports::{Location, Text};

#[derive(derive_more::Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[display("{}", _0.display())]
pub struct Argument(OsString);

impl Argument {
    #[must_use]
    pub fn new(spoken: OsString) -> Argument {
        Argument(spoken)
    }

    #[must_use]
    pub fn named<Named: FromStr>(&self) -> Option<Named> {
        self.0.to_str()?.parse().into_iter().next()
    }
}

impl From<&Text> for Argument {
    fn from(said: &Text) -> Argument {
        Argument(OsString::from(said.as_ref()))
    }
}

impl From<&Argument> for Location {
    fn from(argument: &Argument) -> Location {
        Location::from(argument.0.clone())
    }
}
