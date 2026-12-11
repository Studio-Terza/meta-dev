use std::fmt;
use std::num::{NonZeroU32, NonZeroU64};
use std::str::FromStr;

use digest_ports::Hex;
use grammar::Grammar;
use grammar::github::{Remote, Slug};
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

#[derive(serde::Deserialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(try_from = "String")]
pub struct Repository {
    owner: Owner,
    name: Named,
}

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Owner(String);

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Named(String);

#[derive(Debug, thiserror::Error)]
#[error("a repository is an owner of letters, digits, '-' or '_', a '/', and a name that may hold '.' too")]
pub struct Unowned;

impl PullNumber {
    pub fn counted<Held>(self, built: impl FnOnce(NonZeroU32) -> Held) -> Held {
        built(self.0)
    }
}

impl Repository {
    pub fn made<'held, Held>(&'held self, built: impl FnOnce(&'held Owner, &'held Named) -> Held) -> Held {
        built(&self.owner, &self.name)
    }

    #[must_use]
    pub fn remote(url: &str) -> Option<Repository> {
        Remote::read(url).map(|remote| remote.made(Repository::from))
    }
}

impl From<Slug<'_>> for Repository {
    fn from(slug: Slug<'_>) -> Repository {
        Repository { owner: Owner(slug.owner.to_owned()), name: Named(slug.name.to_owned()) }
    }
}

impl TryFrom<String> for Repository {
    type Error = Unowned;

    fn try_from(text: String) -> Result<Repository, Unowned> {
        text.parse()
    }
}

impl FromStr for Repository {
    type Err = Unowned;

    fn from_str(text: &str) -> Result<Repository, Unowned> {
        Slug::read(text).map(Repository::from).ok_or(Unowned)
    }
}

impl fmt::Display for Repository {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}/{}", self.owner, self.name)
    }
}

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
