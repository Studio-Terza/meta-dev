use std::str::FromStr;

use grammar::Grammar;
use grammar::lines::Lines;
use grammar::report::BranchName;
use json_derive::Foreign;
use newtype_derive::Parsed;

#[derive(Foreign, derive_more::Display, Parsed, Clone, Debug, PartialEq, Eq)]
pub struct Branch(String);

#[derive(Debug, thiserror::Error)]
#[error("not a branch name of the form area/topic")]
pub struct Unbranched;

impl From<BranchName<'_>> for Branch {
    fn from(lexed: BranchName<'_>) -> Branch {
        Branch(lexed.to_string())
    }
}

impl Grammar<'_> for Branch {
    type Unread = Unbranched;

    fn parsed(printed: &str) -> Result<Branch, Unbranched> {
        Lines::from(printed).into_iter().next().ok_or(Unbranched).and_then(|line| line.parse())
    }
}

impl FromStr for Branch {
    type Err = Unbranched;

    fn from_str(text: &str) -> Result<Branch, Unbranched> {
        BranchName::read(text).map(Branch::from).ok_or(Unbranched)
    }
}
