use std::fmt;
use std::str::FromStr;

use digest_ports::Hex;
use newtype_derive::{Parsed, Serialize};
use store_derive::Spelled;

#[derive(Spelled, Parsed, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CommitSha(Hex<20>);

#[derive(Debug, thiserror::Error)]
#[error("not a full commit sha of forty hexadecimal digits")]
pub struct Unhexed;

impl FromStr for CommitSha {
    type Err = Unhexed;

    fn from_str(text: &str) -> Result<CommitSha, Unhexed> {
        text.parse().map(CommitSha).map_err(|_unread| Unhexed)
    }
}

impl fmt::Display for CommitSha {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.0, formatter)
    }
}
