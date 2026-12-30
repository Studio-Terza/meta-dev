use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io;

use file_ports::Location;
use newtype::Newtype;

use crate::Heard;

pub trait Environment {
    fn variables(&self) -> Variables;

    fn input(&self) -> io::Result<Heard>;
}

#[derive(Clone, Debug)]
pub struct Variables {
    named: BTreeMap<OsString, OsString>,
    input: Vec<u8>,
}

impl Variables {
    #[must_use]
    pub fn hearing(self, input: String) -> Variables {
        Variables { named: self.named, input: input.into_bytes() }
    }

    #[must_use]
    pub fn spelled(&self, name: &str) -> Option<String> {
        self.named.get(OsStr::new(name))?.to_str().map(str::to_owned)
    }

    #[must_use]
    pub fn located(&self, name: &str) -> Option<Location> {
        self.named.get(OsStr::new(name)).map(Location::new)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variable {
    name: OsString,
    value: OsString,
}

impl Variable {
    #[must_use]
    pub fn new(name: OsString, value: OsString) -> Variable {
        Variable { name, value }
    }
}

impl FromIterator<Variable> for Variables {
    fn from_iter<Named: IntoIterator<Item = Variable>>(variables: Named) -> Variables {
        let named = variables.into_iter().map(|Variable { name, value }| (name, value)).collect();
        Variables { named, input: Vec::new() }
    }
}

impl Environment for Variables {
    fn variables(&self) -> Variables {
        self.clone()
    }

    fn input(&self) -> io::Result<Heard> {
        io::read_to_string(self.input.as_slice()).map(Heard::new)
    }
}
