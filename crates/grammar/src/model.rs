use file_ports::Text;
use json_derive::Foreign;
use logos::Logos;

use crate::{Grammar, Prefixed, Unread, Whole};

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Lexeme {
    #[regex("claude-([0-9]+-)*opus")]
    Opus,
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Opus;

impl Grammar for Opus {
    type Unread = Unread;

    fn parsed(text: &Text) -> Result<Opus, Unread> {
        Whole::prefixed(text).map(|Prefixed { token: Lexeme::Opus, .. }| Opus).ok_or(Unread)
    }
}
