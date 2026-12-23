use std::ffi::{OsStr, OsString};

use file_ports::Location;
use variant_ports::Enumerated;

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

    #[must_use]
    pub fn named<Named: Enumerated + Copy + Into<&'static str>>(&self) -> Option<Named> {
        Named::VARIANTS.iter().copied().find(|known| self.0 == (*known).into())
    }
}
