use std::fmt;
use std::num::NonZeroU32;
use std::str::FromStr;

use grammar::Grammar;
use grammar::detail::{Cited, Delivery};
use newtype::{Checked, CheckedDeserialize, Deserialize, Display, Newtype, Ours, Serialize};

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Detail {
    project: Project,
    detail: DetailNumber,
}

#[derive(Newtype, Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct DetailNumber(NonZeroU32);

#[derive(Newtype, CheckedDeserialize, Serialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[newtype(checked)]
pub(crate) struct Project(String);

#[derive(Debug, thiserror::Error)]
#[error("a project is named in lowercase letters, digits and hyphens")]
pub(crate) struct Unprojected;

#[derive(Debug, thiserror::Error)]
#[error("a detail is cited as project#Dn")]
pub(crate) struct Uncited;

#[derive(Newtype, CheckedDeserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[newtype(checked)]
pub(crate) struct MessageRef(String);

#[derive(Debug, thiserror::Error)]
#[error("a message id is eight or more hexadecimal digits")]
pub(crate) struct Unreferenced;

impl Detail {
    pub fn new(project: Project, detail: DetailNumber) -> Detail {
        Detail { project, detail }
    }

    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn number(&self) -> DetailNumber {
        self.detail
    }

    pub fn cited(&self, delivery: Delivery) -> Option<Cited<'_>> {
        Cited::new(&self.project.0, self.detail.0, delivery)
    }
}

impl From<Cited<'_>> for Detail {
    fn from(cited: Cited<'_>) -> Detail {
        Detail { project: Project(cited.project().to_owned()), detail: DetailNumber(cited.detail()) }
    }
}

impl FromStr for Detail {
    type Err = Uncited;

    fn from_str(text: &str) -> Result<Detail, Uncited> {
        Cited::read(text).map(Detail::from).ok_or(Uncited)
    }
}

impl fmt::Display for Detail {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let cited = self.cited(Delivery::Complete).ok_or(fmt::Error)?;
        write!(formatter, "{cited}")
    }
}

impl MessageRef {
    const SHORTEST: usize = 8;
}

impl Checked for MessageRef {
    type Error = Unreferenced;

    fn checked(text: &String) -> Result<&String, Unreferenced> {
        let hexadecimal = text.chars().all(|letter| letter.is_ascii_hexdigit());
        (hexadecimal && text.len() >= MessageRef::SHORTEST).then_some(text).ok_or(Unreferenced)
    }
}

impl Checked for Project {
    type Error = Unprojected;

    fn checked(text: &String) -> Result<&String, Unprojected> {
        Cited::new(text, NonZeroU32::MIN, Delivery::Complete).map(|_cited| text).ok_or(Unprojected)
    }
}
