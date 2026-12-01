use std::ops::Range;

use derive::Foreign;
use invariants::Ignoring;
use logos::Logos;

use crate::{Grammar, Unlexed};

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Piece {
    #[regex(":[0-9]+:[0-9]+: ")]
    Place,
    #[regex("[^:]+")]
    Text,
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct MutantName<'text> {
    file: &'text str,
    said: &'text str,
}

impl<'text> Grammar<'text> for MutantName<'text> {
    fn read(text: &'text str) -> Option<MutantName<'text>> {
        let lexed = Piece::lexer(text).spanned().take(2);
        let leading: Vec<(Piece, Range<usize>)> =
            lexed.map_while(|(piece, span)| piece.ignoring(Unlexed::NotThisGrammar).map(|read| (read, span))).collect();
        match leading.as_slice() {
            [(Piece::Text, file), (Piece::Place, place)] => {
                Some(MutantName { file: text.get(file.clone())?, said: text.get(place.end..)? })
            }
            [..] => None,
        }
    }
}

impl<'text> MutantName<'text> {
    #[must_use]
    pub fn file(&self) -> &'text str {
        self.file
    }

    #[must_use]
    pub fn said(&self) -> &'text str {
        self.said
    }
}
