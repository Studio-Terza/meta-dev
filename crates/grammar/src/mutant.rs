use std::ops::Range;

use invariants::Ignoring;
use logos::Logos;

use crate::{Grammar, Unlexed};

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Piece {
    #[token(":")]
    Colon,
    #[regex("[^:]+")]
    Text,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MutantName<'text> {
    file: &'text str,
    said: &'text str,
}

impl MutantName<'_> {
    const PLACED: usize = 3;
}

impl<'text> Grammar<'text> for MutantName<'text> {
    fn read(text: &'text str) -> Option<MutantName<'text>> {
        let lexed = Piece::lexer(text).spanned();
        let spans: Vec<(Piece, Range<usize>)> = lexed
            .filter_map(|(piece, span)| piece.ignoring(Unlexed::NotThisGrammar).map(|read| (read, span)))
            .collect();
        let file =
            spans.first().filter(|(piece, _)| *piece == Piece::Text).and_then(|(_, span)| text.get(span.clone()))?;
        let colons: Vec<usize> =
            spans.iter().filter(|(piece, _)| *piece == Piece::Colon).map(|(_, span)| span.end).collect();
        let said = text.get(*colons.get(MutantName::PLACED - 1)?..)?;
        Some(MutantName { file, said })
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
