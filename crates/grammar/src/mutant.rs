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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MutantName<'text> {
    file: &'text str,
    said: &'text str,
}

impl<'text> Grammar<'text> for MutantName<'text> {
    fn read(text: &'text str) -> Option<MutantName<'text>> {
        let mut lexed = Piece::lexer(text).spanned();
        let mut next =
            || lexed.next().and_then(|(piece, span)| piece.ignoring(Unlexed::NotThisGrammar).map(|read| (read, span)));
        match [next(), next()] {
            [Some((Piece::Text, file)), Some((Piece::Place, place))] => {
                Some(MutantName { file: text.get(file)?, said: text.get(place.end..)? })
            }
            [_, _] => None,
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
