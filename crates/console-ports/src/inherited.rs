use std::env::{args_os, var_os, vars_os};
use std::ffi::{OsStr, OsString};

use port_derive::Real;

use crate::{Argument, Variable, Variables};

#[derive(Real, Clone, Copy, Debug, Default)]
pub struct Inherited;

impl Inherited {
    #[must_use]
    pub fn variable(self, name: &OsStr) -> Option<OsString> {
        var_os(name)
    }

    #[must_use]
    pub fn variables(self) -> Variables {
        vars_os().map(|(name, value)| Variable::new(name, value)).collect()
    }

    #[must_use]
    pub fn arguments(self) -> Vec<Argument> {
        args_os().skip(1).map(Argument::new).collect()
    }
}
