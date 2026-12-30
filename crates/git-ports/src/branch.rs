use std::fmt;
use std::str::FromStr;

use grammar::{Listing, Spelt, Whole};
use json_derive::Foreign;
use logos::Logos;
use newtype_derive::Parsed;

#[derive(Foreign, Parsed, Clone, Debug, PartialEq, Eq)]
pub struct Branch(String);

#[derive(Debug, thiserror::Error)]
#[error("not a branch name of the form area/topic")]
pub struct Unbranched;

#[derive(Logos, json_derive::Foreign, Clone, Debug, PartialEq, Eq)]
enum Named {
    #[regex("[a-z0-9][a-z0-9-]*(/[a-z0-9][a-z0-9-]*)+", |name| Branch(name.slice().to_owned()))]
    Branch(Branch),
}

impl FromStr for Branch {
    type Err = Unbranched;

    fn from_str(text: &str) -> Result<Branch, Unbranched> {
        Whole::of(text).map(|Named::Branch(branch)| branch).ok_or(Unbranched)
    }
}

impl Listing for Branch {
    type Item = Branch;
    type Unread = Unbranched;

    fn listed(printed: &str) -> Result<Vec<Branch>, Unbranched> {
        Branch::lined(printed)
    }
}

impl fmt::Display for Branch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
