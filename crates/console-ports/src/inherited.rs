use std::env;
use std::ffi::{OsStr, OsString};

use file_ports::Location;
use port_core::Real;

use crate::{Argument, Variable, Variables};

#[derive(Real, Clone, Copy, Debug, Default)]
pub struct Inherited;

impl Inherited {
    #[must_use]
    pub fn variable(self, name: &OsStr) -> Option<OsString> {
        env::var_os(name)
    }

    #[must_use]
    pub fn variables(self) -> Variables {
        env::vars_os().map(|(name, value)| Variable::new(name, value)).collect()
    }

    #[must_use]
    pub fn arguments(self) -> Vec<Argument> {
        env::args_os().skip(1).map(Argument::new).collect()
    }

    #[must_use]
    pub fn temporary(self) -> Location {
        Location::from(env::temp_dir())
    }
}
