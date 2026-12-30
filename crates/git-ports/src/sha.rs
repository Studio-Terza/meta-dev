use std::fmt;
use std::str::FromStr;

use digest_ports::Hex;
use newtype_derive::Parsed;
use store_derive::Spelled;

#[derive(Spelled, Parsed, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CommitSha([u8; 20]);

#[derive(Debug, thiserror::Error)]
#[error("not a full commit sha of forty hexadecimal digits")]
pub struct Unhexed;

impl FromStr for CommitSha {
    type Err = Unhexed;

    fn from_str(text: &str) -> Result<CommitSha, Unhexed> {
        Hex::decoded(text).map(CommitSha).ok_or(Unhexed)
    }
}

impl fmt::Display for CommitSha {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&Hex::encoded(self.0))
    }
}
