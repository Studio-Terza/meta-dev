use std::str::FromStr;

pub(crate) use cites::{Detail, DetailNumber, Project};
use newtype_derive::{Display, Parsed, Serialize};

#[derive(Parsed, Display, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct MessageRef(String);

#[derive(Debug, thiserror::Error)]
#[error("a message id is eight or more hexadecimal digits")]
pub(crate) struct Unreferenced;

impl MessageRef {
    const SHORTEST: usize = 8;
}

impl FromStr for MessageRef {
    type Err = Unreferenced;

    fn from_str(text: &str) -> Result<MessageRef, Unreferenced> {
        let hexadecimal = text.chars().all(|letter| letter.is_ascii_hexdigit());
        let referred = hexadecimal && text.len() >= MessageRef::SHORTEST;
        referred.then(|| MessageRef(text.to_owned())).ok_or(Unreferenced)
    }
}
