use std::str::FromStr;

use file_ports::{Location, Naming};
use grammar::Spelt;
use newtype_derive::{Arbitrary, Display, Parsed, Serialize};
use store_derive::Column;

use crate::blank::Blank;

#[derive(Parsed, Arbitrary, Column, Display, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[newtype(checked)]
pub struct SessionId(String);

impl SessionId {
    const TRANSCRIPT: &'static str = "jsonl";

    #[must_use]
    pub fn transcript(path: &Location) -> Option<SessionId> {
        path.name(Naming::Extension).filter(|extension| *extension == SessionId::TRANSCRIPT)?;
        path.name(Naming::Stem).and_then(SessionId::spelled)
    }
}

impl FromStr for SessionId {
    type Err = Blank;

    fn from_str(text: &str) -> Result<SessionId, Blank> {
        text.chars().next().map(|_first| SessionId(text.to_owned())).ok_or(Blank)
    }
}
