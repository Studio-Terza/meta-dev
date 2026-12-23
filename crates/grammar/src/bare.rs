use file_ports::Text;
use json_derive::Foreign;
use logos::Logos;

use crate::{Grammar, Unread, Whole};

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Lexeme {
    #[regex(r"[A-Za-z0-9_][A-Za-z0-9_-]*")]
    Bare,
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bare;

impl Grammar for Bare {
    type Unread = Unread;

    fn parsed(text: &Text) -> Result<Bare, Unread> {
        Whole::exactly(text).map(|[Lexeme::Bare]| Bare).ok_or(Unread)
    }
}
