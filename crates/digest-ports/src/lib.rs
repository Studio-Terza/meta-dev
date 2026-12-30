use std::fmt;
use std::str::FromStr;

use hex::{FromHex, FromHexError};
use json_ports::{Ours, Provenance};
use serde::de::Error;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use sha2::{Digest, Sha256};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Hex<const COUNT: usize>([u8; COUNT]);

#[derive(serde::Serialize, serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(transparent)]
pub struct Digested(Hex<32>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Stamp(i32);

impl Provenance for Digested {
    type Origin = Ours;
}

impl Digested {
    #[must_use]
    pub fn of(bytes: &[u8]) -> Digested {
        Digested(Hex(Sha256::digest(bytes).into()))
    }
}

impl Stamp {
    #[must_use]
    pub fn of(schema: &str) -> Stamp {
        let [first, second, third, fourth, ..] = Digested::of(schema.as_bytes()).0.0;
        Stamp(i32::from_be_bytes([first, second, third, fourth]))
    }

    #[must_use]
    pub fn stored(number: i32) -> Stamp {
        Stamp(number)
    }
}

impl fmt::Display for Stamp {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, formatter)
    }
}

impl fmt::LowerHex for Stamp {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::LowerHex::fmt(&self.0, formatter)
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

impl<const COUNT: usize> Serialize for Hex<COUNT> {
    fn serialize<Leaving: Serializer>(&self, leaving: Leaving) -> Result<Leaving::Ok, Leaving::Error> {
        leaving.collect_str(self)
    }
}

impl<'arriving, const COUNT: usize> Deserialize<'arriving> for Hex<COUNT>
where
    [u8; COUNT]: FromHex<Error = FromHexError>,
{
    fn deserialize<Arriving: Deserializer<'arriving>>(arriving: Arriving) -> Result<Hex<COUNT>, Arriving::Error> {
        String::deserialize(arriving)?.parse().map_err(Arriving::Error::custom)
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
