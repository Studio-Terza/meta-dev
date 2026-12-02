use std::fmt;

use grammar::Grammar;
use grammar::report::BranchName;

#[derive(serde::Deserialize, Clone, Debug, PartialEq, Eq)]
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

impl fmt::Display for Branch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}
