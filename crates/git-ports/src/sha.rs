use std::str::FromStr;

use digest_ports::{Hexed, Unhexed};
use newtype_derive::{Display, Parsed, Spelled};

#[derive(Spelled, Parsed, Display, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct CommitSha(Hexed<20>);

impl FromStr for CommitSha {
    type Err = Unhexed;

    fn from_str(text: &str) -> Result<CommitSha, Unhexed> {
        text.parse().map(CommitSha)
    }
}
