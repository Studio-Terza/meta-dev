use std::str::FromStr;

use grammar::Whole;
use json_derive::Shaped;
use logos::Logos;
use newtype_derive::{Display, Parsed, Serialize};
use store_derive::Column;

#[derive(Debug, thiserror::Error)]
#[error("{0:?} is not a message uuid, which is one bare word of letters, digits, '_' and '-', not starting with '-'")]
pub struct Unbare(String);

#[derive(Parsed, Column, Display, Shaped, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[newtype(checked)]
pub struct Uuid(String);

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
enum Bare {
    #[regex("[A-Za-z0-9_][A-Za-z0-9_-]*")]
    Word,
}

impl FromStr for Uuid {
    type Err = Unbare;

    fn from_str(text: &str) -> Result<Uuid, Unbare> {
        let only = Whole::of(text);
        only.map(|Bare::Word| Uuid(text.to_owned())).ok_or_else(|| Unbare(text.to_owned()))
    }
}
