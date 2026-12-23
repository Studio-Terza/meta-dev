use file_ports::Text;
use invariants::Ignoring;
use json_derive::Foreign;
use logos::Logos;
use timer_ports::Timeout;

use crate::{Grammar, Unlexed, Unread, Whole};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unit {
    Second,
    Minute,
    Hour,
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Piece {
    #[regex("[0-9]+", |lexer| lexer.slice().parse().map(Span).ignoring(Unlexed::OutOfRange))]
    Counted(Span),
    #[token("s", |_lexer| Unit::Second)]
    #[token("m", |_lexer| Unit::Minute)]
    #[token("h", |_lexer| Unit::Hour)]
    Unit(Unit),
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Span(u32);

impl Grammar for Span {
    type Unread = Unread;

    fn parsed(text: &Text) -> Result<Span, Unread> {
        let pieces: Vec<Piece> = Whole::tokens(text).ok_or(Unread)?;
        let (counted, []) = pieces.as_chunks() else { return Err(Unread) };
        let spans = counted.iter().map(|pair| match pair {
            [Piece::Counted(Span(count)), Piece::Unit(unit)] => count.checked_mul(match unit {
                Unit::Second => 1,
                Unit::Minute => 60,
                Unit::Hour => 60 * 60,
            }),
            [Piece::Counted(_) | Piece::Unit(_), _] => None,
        });
        spans.reduce(|sum, next| sum?.checked_add(next?)).flatten().map(Span).ok_or(Unread)
    }
}

impl Span {
    #[must_use]
    pub fn timeout(self) -> Timeout {
        Timeout::new(self.0)
    }
}
