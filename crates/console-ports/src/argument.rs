use std::ffi::OsString;
use std::fmt;
use std::str::FromStr;

use file_ports::Location;
use grammar::{Grammar, Whole};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Argument(OsString);

impl Argument {
    #[must_use]
    pub fn new(spoken: OsString) -> Argument {
        Argument(spoken)
    }

    #[must_use]
    pub fn read<Held: Grammar>(&self) -> Option<Held> {
        self.0.to_str().and_then(Held::read)
    }

    #[must_use]
    pub fn spelled<Held: FromStr>(&self) -> Option<Held> {
        self.0.to_str().and_then(Whole::spelled)
    }
}

impl PartialEq<str> for Argument {
    fn eq(&self, word: &str) -> bool {
        self.0 == *word
    }
}

impl fmt::Display for Argument {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}", self.0.display())
    }
}

impl From<&Argument> for Location {
    fn from(argument: &Argument) -> Location {
        Location::new(&argument.0)
    }
}
