use std::fmt;
use std::str::FromStr;

use grammar::Whole;
use json_derive::Foreign;
use logos::Logos;
use newtype_derive::Parsed;

#[derive(Foreign, Parsed, Clone, Debug, PartialEq, Eq)]
pub struct Branch(String);

#[derive(Debug, thiserror::Error)]
#[error("not a branch name of the form area/topic")]
pub struct Unbranched;

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
#[logos(skip "\n")]
enum Named {
    #[regex("[a-z0-9][a-z0-9-]*(/[a-z0-9][a-z0-9-]*)+", |name| Branch(name.slice().to_owned()))]
    Branch(Branch),
}

impl FromStr for Branch {
    type Err = Unbranched;

    fn from_str(text: &str) -> Result<Branch, Unbranched> {
        Whole::lexed(text).and_then(Whole::only).map(|Named::Branch(branch)| branch).ok_or(Unbranched)
    }
}

impl fmt::Display for Branch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
