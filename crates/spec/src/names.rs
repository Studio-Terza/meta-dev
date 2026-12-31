use std::num::NonZeroU32;
use std::str::FromStr;

use grammar::Whole;
use logos::Logos;
use newtype_derive::{Deserialize, Display, Parsed, Serialize};

#[derive(Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct DetailNumber(NonZeroU32);

#[derive(Parsed, Serialize, Display, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Project(String);

#[derive(Parsed, Serialize, Display, Clone, Debug, PartialEq, Eq)]
pub(crate) struct CheckName(String);

#[derive(Debug, thiserror::Error)]
#[error("a project is named in lowercase letters, digits and hyphens")]
pub(crate) struct Unprojected;

#[derive(Debug, thiserror::Error)]
#[error("a check name is blank or holds a control character")]
pub(crate) struct Unnamed;

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
enum Named {
    #[regex("[a-z0-9-]+")]
    Project,
}

impl FromStr for Project {
    type Err = Unprojected;

    fn from_str(text: &str) -> Result<Project, Unprojected> {
        Whole::of(text).map(|Named::Project| Project(text.to_owned())).ok_or(Unprojected)
    }
}

impl FromStr for CheckName {
    type Err = Unnamed;

    fn from_str(text: &str) -> Result<CheckName, Unnamed> {
        let named = text.chars().next().is_some() && text.chars().all(|letter| !letter.is_control());
        named.then(|| CheckName(text.to_owned())).ok_or(Unnamed)
    }
}
