use derive::Foreign;
use invariants::Ignoring;
use logos::Logos;

use crate::{Grammar, Unlexed, Whole};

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
    fn read(text: &str) -> Option<Span> {
        let pieces: Vec<Piece> = Whole::tokens(text)?;
        let first = pieces.first().map(|_first| Some(0_u32));
        let total = pieces.iter().fold(first.flatten(), |sum, Piece::Seconds(seconds)| sum?.checked_add(*seconds));
        total.map(Span)
    }
}

impl Span {
    fn counted(slice: &str, unit: u32) -> Option<u32> {
        let digits = slice.get(..slice.len().saturating_sub(1))?;
        digits.parse::<u32>().ignoring(Unlexed::OutOfRange)?.checked_mul(unit)
    }

    #[must_use]
    pub fn seconds(self) -> u32 {
        self.0
    }
}
