use std::fmt;
use std::io::Write;

use invariants::Ignoring;

use crate::ignored::Ignored;

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Bytes(Vec<u8>);

impl Bytes {
    #[must_use]
    pub fn new(bytes: Vec<u8>) -> Bytes {
        Bytes(bytes)
    }

    #[must_use]
    pub fn read(&self) -> &[u8] {
        &self.0
    }

    #[must_use]
    pub fn into_inner(self) -> Vec<u8> {
        self.0
    }
}

impl<Shown: fmt::Display + ?Sized> From<&Shown> for Bytes {
    fn from(shown: &Shown) -> Bytes {
        let mut bytes = Vec::new();
        write!(bytes, "{shown}").ignoring(Ignored::Unformattable).map_or_else(Bytes::default, |()| Bytes(bytes))
    }
}
