use std::ops::Range;

use invariants::Ignoring;
use json_derive::Foreign;
use logos::Logos;

use crate::{Grammar, Unlexed, Unread};

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Piece {
    #[regex(":[0-9]+:[0-9]+: ")]
    Place,
    #[regex("[^:]+")]
    Text,
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct MutantName<'text> {
    pub file: &'text str,
    pub said: &'text str,
}

impl<'text> Grammar<'text> for MutantName<'text> {
    type Unread = Unread;

    fn parsed(text: &'text str) -> Result<MutantName<'text>, Unread> {
        let lexed = Piece::lexer(text).spanned().take(2);
        let leading: Vec<(Piece, Range<usize>)> =
            lexed.map_while(|(piece, span)| piece.ignoring(Unlexed::NotThisGrammar).map(|read| (read, span))).collect();
        match leading.as_slice() {
            [(Piece::Text, file), (Piece::Place, place)] => Ok(MutantName {
                file: text.get(file.clone()).ok_or(Unread)?,
                said: text.get(place.end..).ok_or(Unread)?,
            }),
            [..] => Err(Unread),
        }
    }
}
