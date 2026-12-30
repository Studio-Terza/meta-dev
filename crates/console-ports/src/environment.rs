use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io;

use file_ports::Location;
use grammar::shell::{Assigned, Assignments};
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::Display)]
#[strum(serialize_all = "UPPERCASE")]
pub enum Known {
    Home,
    Pwd,
    Path,
}

impl Variables {
    #[must_use]
    pub fn hearing(self, input: String) -> Variables {
        Variables { named: self.named, input: input.into_bytes() }
    }

    #[must_use]
    pub fn located(&self, known: Known) -> Option<Location> {
        self.named.get(OsStr::new(&known.to_string())).map(Location::new)
    }
}

impl From<&Variables> for Assignments {
    fn from(variables: &Variables) -> Assignments {
        let spelled = variables.named.iter().filter_map(|(name, value)| name.to_str().zip(value.to_str()));
        spelled.map(|(name, value)| Assigned::new(name.to_owned(), value.to_owned())).collect()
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
