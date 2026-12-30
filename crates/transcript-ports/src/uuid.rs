use grammar::Whole;
use json_derive::Shaped;
use logos::Logos;
use newtype::Checked;
use newtype_derive::{Arbitrary, CheckedDeserialize, Display, Newtype, Serialize};
use store_derive::Column;

#[derive(Debug, thiserror::Error)]
#[error("{0:?} is not a message uuid, which is one bare word of letters, digits, '_' and '-', not starting with '-'")]
pub struct Unbare(String);

#[derive(
    Newtype,
    Arbitrary,
    Column,
    Display,
    CheckedDeserialize,
    Shaped,
    Serialize,
    Clone,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
)]
#[newtype(checked, strategy = "[A-Za-z0-9_][A-Za-z0-9_-]{0,36}")]
pub struct Uuid(String);

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Bare {
    #[regex("[A-Za-z0-9_][A-Za-z0-9_-]*")]
    Word,
}

impl Checked for Uuid {
    type Error = Unbare;

    fn checked(text: &String) -> Result<&String, Unbare> {
        Whole::exactly(text).map(|[Bare::Word]| text).ok_or_else(|| Unbare(text.clone()))
    }
}
