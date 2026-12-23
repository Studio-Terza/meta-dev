use std::str::FromStr;

use file_ports::Text;
use hex::{FromHex, FromHexError, encode};
use sha2::{Digest, Sha256};

#[derive(derive_more::Display, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[display("{}", encode(_0))]
pub struct Hexed<const COUNT: usize>([u8; COUNT]);

#[derive(Clone, Debug, PartialEq, thiserror::Error)]
#[error(transparent)]
pub struct Unhexed(#[from] FromHexError);

#[derive(derive_more::Display, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Digested(Hexed<32>);

impl Digested {
    #[must_use]
    pub fn of(text: &Text) -> Digested {
        Digested(Hexed(Sha256::digest(text.as_ref()).into()))
    }
}

impl From<Digested> for i32 {
    fn from(digested: Digested) -> i32 {
        let [first, second, third, fourth, ..] = digested.0.0;
        i32::from_be_bytes([first, second, third, fourth])
    }
}

impl<const COUNT: usize> FromStr for Hexed<COUNT>
where
    [u8; COUNT]: FromHex<Error = FromHexError>,
{
    type Err = Unhexed;

    fn from_str(text: &str) -> Result<Hexed<COUNT>, Unhexed> {
        Ok(Hexed(FromHex::from_hex(text)?))
    }
}
