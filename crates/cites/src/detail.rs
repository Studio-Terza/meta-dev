use std::fmt;
use std::num::NonZeroU32;
use std::str::FromStr;

use grammar::Whole;
use json_derive::Ours;
use logos::Logos;
use newtype::Checked;
use newtype_derive::{CheckedDeserialize, Deserialize, Display, Newtype, Serialize};

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq, PartialOrd, Ord)]
pub struct Detail {
    project: Project,
    detail: DetailNumber,
}

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DetailNumber(NonZeroU32);

#[derive(Newtype, CheckedDeserialize, Serialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[newtype(checked)]
pub struct Project(String);

#[derive(Debug, thiserror::Error)]
#[error("a project is named in lowercase letters, digits and hyphens")]
pub struct Unprojected;

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
enum Part {
    #[regex("[a-z0-9-]+", |part| Project(part.slice().to_owned()))]
    Project(Project),
    #[regex("#D[0-9]+", |part| part.slice().get(2..).and_then(Whole::spelled).map(DetailNumber))]
    Number(DetailNumber),
}

impl Detail {
    #[must_use]
    pub fn new(project: Project, detail: DetailNumber) -> Detail {
        Detail { project, detail }
    }

    #[must_use]
    pub fn project(&self) -> &Project {
        &self.project
    }

    #[must_use]
    pub fn number(&self) -> DetailNumber {
        self.detail
    }
}

impl FromStr for Detail {
    type Err = Unprojected;

    fn from_str(text: &str) -> Result<Detail, Unprojected> {
        match Whole::exactly(text) {
            Some([Part::Project(project), Part::Number(detail)]) => Ok(Detail { project, detail }),
            Some([Part::Project(_) | Part::Number(_), _]) | None => Err(Unprojected),
        }
    }
}

impl fmt::Display for Detail {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}#D{}", self.project, self.detail)
    }
}

impl Checked for Project {
    type Error = Unprojected;

    fn checked(text: &String) -> Result<&String, Unprojected> {
        match Whole::exactly(text) {
            Some([Part::Project(_)]) => Ok(text),
            Some([Part::Number(_)]) | None => Err(Unprojected),
        }
    }
}
