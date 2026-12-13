use std::ffi::{OsStr, OsString};

use file_ports::Location;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Argument(OsString);

impl Argument {
    #[must_use]
    pub fn new(spoken: OsString) -> Argument {
        Argument(spoken)
    }

    #[must_use]
    pub fn as_os_str(&self) -> &OsStr {
        &self.0
    }

    #[must_use]
    pub fn path(&self) -> Location {
        Location::new(&self.0)
    }

    #[must_use]
    pub fn text(&self) -> Option<&str> {
        self.0.to_str()
    }

    #[must_use]
    pub fn lossy(&self) -> String {
        self.0.to_string_lossy().into_owned()
    }
}

impl Argument {
    #[must_use]
    pub fn spells<Named: Into<&'static str>>(&self, named: Named) -> Option<&Argument> {
        Some(self).filter(|argument| argument.0 == named.into())
    }
}
