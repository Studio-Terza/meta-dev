use std::fmt;
use std::str::FromStr;

use hex::{FromHex, FromHexError};
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Hex<const COUNT: usize>([u8; COUNT]);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Digested(Hex<32>);

impl Digested {
    #[must_use]
    pub fn of(bytes: &[u8]) -> Digested {
        Digested(Hex(Sha256::digest(bytes).into()))
    }

    #[must_use]
    pub fn number(self) -> i32 {
        let [first, second, third, fourth, ..] = self.0.0;
        i32::from_be_bytes([first, second, third, fourth])
    }
}

impl fmt::Display for Digested {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, formatter)
    }
}

impl<const COUNT: usize> fmt::Display for Hex<COUNT> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&hex::encode(self.0))
    }
}

impl<const COUNT: usize> FromStr for Hex<COUNT>
where
    [u8; COUNT]: FromHex<Error = FromHexError>,
{
    type Err = FromHexError;

    fn from_str(text: &str) -> Result<Hex<COUNT>, FromHexError> {
        <[u8; COUNT]>::from_hex(text).map(Hex)
    }
}
