use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString};
use std::io;

use newtype::Newtype;

use crate::Heard;

pub trait Environment {
    fn variable(&self, name: &OsStr) -> Option<OsString>;

    fn variables(&self) -> Variables;

    fn input(&self) -> io::Result<Heard>;
}

#[derive(Clone, Debug)]
pub struct Variables {
    named: BTreeMap<OsString, OsString>,
    heard: Heard,
}

impl Variables {
    #[must_use]
    pub fn hearing(self, heard: Heard) -> Variables {
        Variables { named: self.named, heard }
    }

    #[must_use]
    pub fn spelled(&self, name: &str) -> Option<String> {
        self.variable(OsStr::new(name))?.to_str().map(str::to_owned)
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
        Variables { named, heard: Heard::new(String::new()) }
    }
}

impl Environment for Variables {
    fn variable(&self, name: &OsStr) -> Option<OsString> {
        self.named.get(name).cloned()
    }

    fn variables(&self) -> Variables {
        self.clone()
    }

    fn input(&self) -> io::Result<Heard> {
        Ok(self.heard.clone())
    }
}
