use std::fmt;
use std::num::{NonZeroU32, NonZeroU64};
use std::str::FromStr;

use digest_ports::Hex;
use newtype::{Checked, CheckedDeserialize, Deserialize, Display, Newtype, Parsed, Serialize, Spelled};

#[derive(Newtype, Display, Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PullNumber(NonZeroU32);

#[derive(Newtype, Display, Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RunId(NonZeroU64);

#[derive(Spelled, Parsed, Clone, Copy, Debug, PartialEq, Eq)]
pub struct CommitSha([u8; 20]);

#[derive(Debug, thiserror::Error)]
#[error("not a full commit sha of forty hexadecimal digits")]
pub struct Unhexed;

#[derive(Newtype, Display, CheckedDeserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[newtype(checked)]
pub struct CheckName(String);

#[derive(Debug, thiserror::Error)]
#[error("a check name is blank or holds a control character")]
pub struct Unnamed;

impl Checked for CheckName {
    type Error = Unnamed;

    fn checked(text: &String) -> Result<&String, Unnamed> {
        let named = text.chars().next().is_some() && text.chars().all(|letter| !letter.is_control());
        named.then_some(text).ok_or(Unnamed)
    }
}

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
