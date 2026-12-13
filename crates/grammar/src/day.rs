use json_derive::Foreign;
use logos::Logos;

use crate::{Grammar, Unread, Whole};

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Lexeme {
    #[regex(r"[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])")]
    Day,
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Day;

impl Grammar<'_> for Day {
    type Unread = Unread;

    fn parsed(text: &str) -> Result<Day, Unread> {
        Whole::exactly(text).map(|[Lexeme::Day]| Day).ok_or(Unread)
    }
}
