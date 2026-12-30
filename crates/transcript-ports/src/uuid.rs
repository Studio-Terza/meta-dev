use std::str::FromStr;

use grammar::Whole;
use json_derive::Shaped;
use logos::Logos;
use newtype_derive::{Arbitrary, Display, Parsed, Serialize};
use store_derive::Column;

#[derive(Debug, thiserror::Error)]
#[error("{0:?} is not a message uuid, which is one bare word of letters, digits, '_' and '-', not starting with '-'")]
pub struct Unbare(String);

#[derive(Parsed, Arbitrary, Column, Display, Shaped, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[newtype(checked, strategy = "[A-Za-z0-9_][A-Za-z0-9_-]{0,36}")]
pub struct Uuid(String);

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Bare {
    #[regex("[A-Za-z0-9_][A-Za-z0-9_-]*")]
    Word,
}

impl FromStr for Uuid {
    type Err = Unbare;

    fn from_str(text: &str) -> Result<Uuid, Unbare> {
        let only = Whole::lexed(text).and_then(Whole::only);
        only.map(|Bare::Word| Uuid(text.to_owned())).ok_or_else(|| Unbare(text.to_owned()))
    }
}
