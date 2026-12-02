use derive::Foreign;
use invariants::Ignoring;
use logos::Logos;

use crate::{Grammar, Unlexed};

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Said<'text> {
    #[regex("Spec: [^\n]+", |lexer| lexer.slice().get(6..), priority = 10, allow_greedy = true)]
    Spec(&'text str),
    #[regex("[^\n]+", allow_greedy = true)]
    Other,
    #[token("\n")]
    Break,
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct SpecTrailer<'text>(&'text str);

impl<'text> Grammar<'text> for SpecTrailer<'text> {
    fn read(message: &'text str) -> Option<SpecTrailer<'text>> {
        SpecTrailer::each(message).pop()
    }
}

impl<'text> SpecTrailer<'text> {
    #[must_use]
    pub fn each(message: &'text str) -> Vec<SpecTrailer<'text>> {
        Said::lexer(message)
            .filter_map(|said| said.ignoring(Unlexed::NotThisGrammar))
            .filter_map(|said| match said {
                Said::Spec(value) => Some(SpecTrailer(value)),
                Said::Other | Said::Break => None,
            })
            .collect()
    }

    #[must_use]
    pub fn value(&self) -> &'text str {
        self.0
    }
}
