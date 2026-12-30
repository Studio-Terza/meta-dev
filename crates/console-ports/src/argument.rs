use std::ffi::OsString;
use std::fmt;

use file_ports::Location;
use grammar::{Spelt, Whole};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Argument(OsString);

impl Argument {
    #[must_use]
    pub fn new(spoken: OsString) -> Argument {
        Argument(spoken)
    }

    #[must_use]
    pub fn spelled<Held: Spelt>(&self) -> Option<Held> {
        self.0.to_str().and_then(Held::spelled)
    }

    #[must_use]
    pub fn word<Word: for<'text> Whole<'text>>(&self) -> Option<Word> {
        self.0.to_str().and_then(Whole::of)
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
