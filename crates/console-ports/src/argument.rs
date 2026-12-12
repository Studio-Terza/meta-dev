use std::ffi::{OsStr, OsString};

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
}
