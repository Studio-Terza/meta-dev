use std::fmt;

use hex::FromHex;
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Digested([u8; 32]);

#[derive(Debug)]
pub struct Hex;

impl Digested {
    #[must_use]
    pub fn of(bytes: &[u8]) -> Digested {
        Digested(Sha256::digest(bytes).into())
    }

    #[must_use]
    pub fn number(self) -> i32 {
        let [first, second, third, fourth, ..] = self.0;
        i32::from_be_bytes([first, second, third, fourth])
    }
}

impl fmt::Display for Digested {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&hex::encode(self.0))
    }
}

impl Hex {
    #[must_use]
    pub fn encoded(bytes: impl AsRef<[u8]>) -> String {
        hex::encode(bytes)
    }

    #[must_use]
    pub fn decoded<const COUNT: usize>(text: &str) -> Option<[u8; COUNT]>
    where
        [u8; COUNT]: FromHex,
    {
        <[u8; COUNT]>::from_hex(text).into_iter().next()
    }
}
