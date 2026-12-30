use std::str::FromStr;

use newtype_derive::{Display, Parsed};

use crate::blank::Blank;

#[derive(json_derive::Foreign, Parsed, Display, Clone, Debug, PartialEq, Eq)]
pub struct AgentId(String);

impl FromStr for AgentId {
    type Err = Blank;

    fn from_str(text: &str) -> Result<AgentId, Blank> {
        text.chars().next().map(|_first| AgentId(text.to_owned())).ok_or(Blank)
    }
}
