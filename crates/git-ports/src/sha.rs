use std::str::FromStr;

use digest_ports::Hex;
use newtype_derive::{Parsed, Spelled};

#[derive(Spelled, Parsed, derive_more::Display, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[display("{}", Hex::encoded(self.0))]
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
