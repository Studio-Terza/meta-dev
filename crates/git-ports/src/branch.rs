use std::str::FromStr;

use file_ports::Text;
use grammar::Grammar;
use grammar::lines::Lines;
use grammar::report::BranchName;
use json_derive::Foreign;
use newtype_derive::Parsed;

#[derive(Foreign, derive_more::Display, Parsed, Clone, Debug, PartialEq, Eq)]
pub struct Branch(BranchName);

#[derive(Debug, thiserror::Error)]
#[error("not a branch name of the form area/topic")]
pub struct Unbranched;

impl From<BranchName> for Branch {
    fn from(lexed: BranchName) -> Branch {
        Branch(lexed)
    }
}

impl Grammar for Branch {
    type Unread = Unbranched;

    fn parsed(printed: &Text) -> Result<Branch, Unbranched> {
        let first = Lines::from(printed).into_iter().next().ok_or(Unbranched)?;
        BranchName::read(&first).map(Branch).ok_or(Unbranched)
    }
}

impl FromStr for Branch {
    type Err = Unbranched;

    fn from_str(text: &str) -> Result<Branch, Unbranched> {
        BranchName::read(&Text::from(text)).map(Branch).ok_or(Unbranched)
    }
}
