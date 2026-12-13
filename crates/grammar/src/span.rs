use std::iter;

use invariants::Ignoring;
use json_derive::Foreign;
use logos::Logos;
use timer_ports::Timeout;

use crate::{Grammar, Unlexed, Unread, Whole};

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Piece {
    #[regex("[0-9]+s", |lexer| Span::counted(lexer.slice(), 1))]
    #[regex("[0-9]+m", |lexer| Span::counted(lexer.slice(), 60))]
    #[regex("[0-9]+h", |lexer| Span::counted(lexer.slice(), 60 * 60))]
    Seconds(u32),
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span(u32);

impl Grammar<'_> for Span {
    type Unread = Unread;

    fn parsed(text: &str) -> Result<Span, Unread> {
        let pieces: Vec<Piece> = Whole::tokens(text).ok_or(Unread)?;
        let first = pieces.first().map(|_first| Some(0_u32));
        let seconds = pieces.iter().map(|Piece::Seconds(seconds)| Some(*seconds));
        let summed = iter::once(first.flatten()).chain(seconds).reduce(|sum, next| sum?.checked_add(next?));
        summed.flatten().map(Span).ok_or(Unread)
    }
}

impl Span {
    fn counted(slice: &str, unit: u32) -> Option<u32> {
        let digits = slice.get(..slice.len().saturating_sub(1))?;
        digits.parse::<u32>().ignoring(Unlexed::OutOfRange)?.checked_mul(unit)
    }

    #[must_use]
    pub fn timeout(self) -> Timeout {
        Timeout::new(self.0)
    }
}
