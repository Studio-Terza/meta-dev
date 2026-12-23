use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt::Display;

use file_ports::{Fault, Text};

use crate::Argument;

pub trait Environment {
    fn variables(&self) -> Variables;

    fn input<Heard: From<Text>>(&self) -> Result<Heard, Fault>;
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Variables(BTreeMap<Argument, Argument>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Variable {
    pub name: Argument,
    pub value: Argument,
}

#[derive(Clone, Debug, Default)]
pub struct Rehearsed {
    pub variables: Vec<Variable>,
    pub input: Text,
}

impl Variables {
    #[must_use]
    pub fn variable(&self, name: impl Display) -> Option<&Argument> {
        self.0.get(&Argument::new(OsString::from(name.to_string())))
    }
}

impl FromIterator<Variable> for Variables {
    fn from_iter<Named: IntoIterator<Item = Variable>>(variables: Named) -> Variables {
        Variables(variables.into_iter().map(|Variable { name, value }| (name, value)).collect())
    }
}

impl Environment for Rehearsed {
    fn variables(&self) -> Variables {
        self.variables.iter().cloned().collect()
    }

    fn input<Heard: From<Text>>(&self) -> Result<Heard, Fault> {
        Ok(self.input.clone().into())
    }
}
