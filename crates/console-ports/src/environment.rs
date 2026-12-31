use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io;

use file_ports::Location;

use crate::Heard;

pub trait Environment {
    fn variables(&self) -> Variables;

    fn input(&self) -> io::Result<Heard>;
}

#[derive(Clone, Debug)]
pub struct Variables(BTreeMap<OsString, OsString>);

#[derive(Clone, Copy, Debug, PartialEq, Eq, strum::Display)]
#[strum(serialize_all = "UPPERCASE")]
pub enum Known {
    Home,
    Pwd,
    Path,
}

impl Variables {
    #[must_use]
    pub fn located(&self, known: Known) -> Option<Location> {
        self.0.get(OsStr::new(&known.to_string())).map(Location::new)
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
        Variables(variables.into_iter().map(|Variable { name, value }| (name, value)).collect())
    }
}
