use file_ports::Text;
use json_derive::Foreign;
use logos::Logos;

use crate::{Grammar, Unread, Whole};

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Lexeme {
    #[regex(r"[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])", |lexer| Text::from(lexer.slice()))]
    Day(Text),
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Day;

impl Grammar for Day {
    type Unread = Unread;

    fn parsed(text: &Text) -> Result<Day, Unread> {
        Whole::exactly(text).map(|[Lexeme::Day(_day)]| Day).ok_or(Unread)
    }
}
