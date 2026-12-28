use std::fmt;
use std::str::FromStr;

use grammar::lines::Lines;
use grammar::{Grammar, Whole};
use json_derive::Foreign;
use logos::Logos;

#[derive(Foreign, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(try_from = "String")]
pub struct Branch(String);

#[derive(Debug, thiserror::Error)]
#[error("not a branch name of the form area/topic")]
pub struct Unbranched;

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
enum Named {
    #[regex("[a-z0-9][a-z0-9-]*(/[a-z0-9][a-z0-9-]*)+", |name| Branch(name.slice().to_owned()))]
    Branch(Branch),
}

impl TryFrom<String> for Branch {
    type Error = Unbranched;

    fn try_from(text: String) -> Result<Branch, Unbranched> {
        text.parse()
    }
}

impl Grammar for Branch {
    type Unread = Unbranched;

    fn parsed(printed: &str) -> Result<Branch, Unbranched> {
        Lines::from(printed).into_iter().next().ok_or(Unbranched).and_then(Branch::try_from)
    }
}

impl FromStr for Branch {
    type Err = Unbranched;

    fn from_str(text: &str) -> Result<Branch, Unbranched> {
        Whole::exactly(text).map(|[Named::Branch(branch)]| branch).ok_or(Unbranched)
    }
}

impl fmt::Display for Branch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
