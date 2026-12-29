pub(crate) use cites::{Detail, DetailNumber, Project};
use newtype::Checked;
use newtype_derive::{CheckedDeserialize, Display, Newtype, Serialize};

#[derive(Newtype, Display, CheckedDeserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[newtype(checked)]
pub(crate) struct MessageRef(String);

#[derive(Debug, thiserror::Error)]
#[error("a message id is eight or more hexadecimal digits")]
pub(crate) struct Unreferenced;

impl MessageRef {
    const SHORTEST: usize = 8;
}

impl Checked for MessageRef {
    type Error = Unreferenced;

    fn checked(text: &String) -> Result<&String, Unreferenced> {
        let hexadecimal = text.chars().all(|letter| letter.is_ascii_hexdigit());
        (hexadecimal && text.len() >= MessageRef::SHORTEST).then_some(text).ok_or(Unreferenced)
    }
}
