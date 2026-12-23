use std::str::FromStr;

use digest_ports::{Hexed, Unhexed};
use file_ports::Text;
use json_derive::Ours;
use newtype_derive::{Display, Parsed, Spelled};

#[derive(Spelled, Parsed, Display, Ours, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(into = "Text")]
pub struct CommitSha(Hexed);

impl From<CommitSha> for Text {
    fn from(sha: CommitSha) -> Text {
        Text::told(&sha)
    }
}

impl FromStr for CommitSha {
    type Err = Unhexed;

    fn from_str(text: &str) -> Result<CommitSha, Unhexed> {
        text.parse().map(CommitSha)
    }
}
