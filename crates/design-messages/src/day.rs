use grammar::Whole;
use logos::Logos;
use newtype::Checked;
use newtype_derive::{Display, Newtype};
use store_derive::Column;

#[derive(Newtype, Column, Display, Clone, Debug, PartialEq, Eq)]
#[newtype(checked)]
pub struct Day(String);

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
#[logos(subpattern day = "[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])")]
pub(crate) enum Dated {
    #[regex("(?&day)")]
    Day,
    #[regex(
        r"(?&day)T[0-9]{2}:[0-9]{2}(:[0-9]{2}(\.[0-9]+)?)?(Z|[+-][0-9]{2}:?[0-9]{2})?",
        |stamp| stamp.slice().get(.."YYYY-MM-DD".len()).map(|day| Day(day.to_owned()))
    )]
    Timed(Day),
}

#[derive(Debug, thiserror::Error)]
#[error("a day is written YYYY-MM-DD")]
pub struct Undated;

impl Checked for Day {
    type Error = Undated;

    fn checked(text: &String) -> Result<&String, Undated> {
        match Whole::exactly(text) {
            Some([Dated::Day]) => Ok(text),
            Some([Dated::Timed(_)]) | None => Err(Undated),
        }
    }
}
