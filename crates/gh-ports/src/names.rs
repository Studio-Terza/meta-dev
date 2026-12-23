use std::str::FromStr;

use file_ports::Text;
use grammar::Grammar;
use grammar::github::{Remote, Slug};
use newtype::Checked;
use newtype_derive::{CheckedDeserialize, Deserialize, Display, Newtype, Parsed, Serialize};
use number_ports::Ordinal;

#[derive(Newtype, Display, Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PullNumber(Ordinal);

#[derive(Newtype, Display, Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RunId(Ordinal);

#[derive(Newtype, Display, CheckedDeserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[newtype(checked)]
pub struct CheckName(Text);

#[derive(Debug, thiserror::Error)]
#[error("a check name is blank or holds a control character")]
pub struct Unnamed;

#[derive(derive_more::Display, Parsed, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[display("{owner}/{name}")]
pub struct Repository {
    owner: Text,
    name: Text,
}

#[derive(Debug, thiserror::Error)]
#[error("a repository is an owner of letters, digits, '-' or '_', a '/', and a name that may hold '.' too")]
pub struct Unowned;

impl PullNumber {
    pub fn counted<Held>(self, built: impl FnOnce(Ordinal) -> Held) -> Held {
        built(self.0)
    }
}

impl Repository {
    pub(crate) fn made<Held>(&self, built: impl FnOnce(&Text, &Text) -> Held) -> Held {
        built(&self.owner, &self.name)
    }
}

impl From<&Slug> for Repository {
    fn from(slug: &Slug) -> Repository {
        Repository { owner: slug.owner.clone(), name: slug.name.clone() }
    }
}

impl From<&Remote> for Repository {
    fn from(remote: &Remote) -> Repository {
        remote.made(|slug| Repository::from(slug))
    }
}

impl FromStr for Repository {
    type Err = Unowned;

    fn from_str(text: &str) -> Result<Repository, Unowned> {
        Slug::read(&Text::from(text)).as_ref().map(Repository::from).ok_or(Unowned)
    }
}

impl Checked for CheckName {
    type Error = Unnamed;

    fn checked(text: Text) -> Result<CheckName, Unnamed> {
        let said = text.as_ref();
        let named = !said.is_empty() && said.chars().all(|letter| !letter.is_control());
        named.then_some(CheckName(text)).ok_or(Unnamed)
    }
}
