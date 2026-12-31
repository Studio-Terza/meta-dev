use std::str::FromStr;

use grammar::Whole;
use logos::Logos;
use newtype_derive::{Display, Parsed, Serialize};
use store_derive::Column;

#[derive(Parsed, Column, Display, Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Day(String);

#[derive(Logos, json_derive::Foreign, Clone, Debug, PartialEq, Eq)]
enum Dated {
    #[regex("[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])")]
    Day,
}

#[derive(Debug, thiserror::Error)]
#[error("a day is written YYYY-MM-DD")]
pub struct Undated;

impl FromStr for Day {
    type Err = Undated;

    fn from_str(text: &str) -> Result<Day, Undated> {
        Whole::of(text).map(|Dated::Day| Day(text.to_owned())).ok_or(Undated)
    }
}
