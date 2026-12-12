use std::fmt;
use std::str::FromStr;

use grammar::Grammar;
use grammar::lines::Lines;
use grammar::report::BranchName;
use json_derive::Foreign;

#[derive(Foreign, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(try_from = "String")]
pub struct Branch(String);

#[derive(Debug, thiserror::Error)]
#[error("not a branch name of the form area/topic")]
pub struct Unbranched;

impl From<BranchName<'_>> for Branch {
    fn from(lexed: BranchName<'_>) -> Branch {
        Branch(lexed.to_string())
    }
}

impl TryFrom<String> for Branch {
    type Error = Unbranched;

    fn try_from(text: String) -> Result<Branch, Unbranched> {
        BranchName::read(&text).map(Branch::from).ok_or(Unbranched)
    }
}

impl Grammar<'_> for Branch {
    type Unread = Unbranched;

    fn parsed(printed: &str) -> Result<Branch, Unbranched> {
        Lines::from(printed).into_iter().next().ok_or(Unbranched).and_then(Branch::try_from)
    }
}

impl FromStr for Branch {
    type Err = Unbranched;

    fn from_str(text: &str) -> Result<Branch, Unbranched> {
        Branch::try_from(text.to_owned())
    }
}

impl fmt::Display for Branch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
