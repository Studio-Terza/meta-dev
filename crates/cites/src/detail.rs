mod stored;

use std::fmt;
use std::num::{NonZeroU32, ParseIntError};
use std::str::FromStr;

use file_ports::Location;
use grammar::{Spelt, Whole};
use json_derive::Ours;
use logos::Logos;
use newtype_derive::{Deserialize, Display, Parsed, Serialize};
use store_derive::Column;

pub use stored::PullDetails;

#[derive(Column, Display, Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PullNumber(NonZeroU32);

impl FromStr for PullNumber {
    type Err = ParseIntError;

    fn from_str(text: &str) -> Result<PullNumber, ParseIntError> {
        text.parse().map(PullNumber)
    }
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq, PartialOrd, Ord)]
pub struct Detail {
    project: Project,
    detail: DetailNumber,
}

#[derive(Column, Deserialize, Serialize, Display, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DetailNumber(NonZeroU32);

impl FromStr for DetailNumber {
    type Err = ParseIntError;

    fn from_str(text: &str) -> Result<DetailNumber, ParseIntError> {
        text.parse().map(DetailNumber)
    }
}

#[derive(Parsed, Column, Serialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Project(String);

#[derive(Debug, thiserror::Error)]
#[error("a project is named in lowercase letters, digits and hyphens")]
pub struct Unprojected;

#[derive(Logos, json_derive::Foreign, Clone, Debug, PartialEq, Eq)]
enum Part {
    #[regex("[a-z0-9-]+", |part| Project(part.slice().to_owned()))]
    Project(Project),
    #[regex("#D[0-9]+", |part| part.slice().get(2..).and_then(DetailNumber::spelled))]
    Number(DetailNumber),
}

impl Detail {
    const SPEC: &'static str = "toml";

    #[must_use]
    pub fn new(project: Project, detail: DetailNumber) -> Detail {
        Detail { project, detail }
    }

    #[must_use]
    pub fn spec(&self) -> Location {
        Location::from(format!("{}.{}", self.project, Detail::SPEC))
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

impl FromStr for Project {
    type Err = Unprojected;

    fn from_str(text: &str) -> Result<Project, Unprojected> {
        match Whole::of(text) {
            Some(Part::Project(project)) => Ok(project),
            Some(Part::Number(_)) | None => Err(Unprojected),
        }
    }
}
