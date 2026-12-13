use invariants::Ignoring;
use json_derive::Foreign;
use logos::Logos;

use crate::detail::Cited;
use crate::{Grammar, Unlexed, Unread};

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
    type Unread = Unread;

    fn parsed(message: &'text str) -> Result<SpecTrailer<'text>, Unread> {
        SpecTrailer::each(message).pop().ok_or(Unread)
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
    pub fn cited(&self) -> Vec<Cited<'text>> {
        Cited::each(self.0)
    }
}
