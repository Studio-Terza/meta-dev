#![deny(clippy::wildcard_enum_match_arm)]

pub mod lines;
pub mod shell;
mod unlexed;

use std::str::FromStr;
use std::vec;

use invariants::Ignoring;
pub use json_ports::{Grammar, Unread};
use logos::Logos;

use unlexed::Unlexed;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Whole<Token>(Vec<Token>);

pub trait Spelt: FromStr {
    #[must_use]
    fn spelled(slice: &str) -> Option<Self> {
        slice.parse::<Self>().ignoring(Unlexed::Refused)
    }
}

impl<Named: FromStr> Spelt for Named {}

impl<Token> Whole<Token> {
    #[must_use]
    pub fn lexed<'text>(text: &'text str) -> Option<Whole<Token>>
    where
        Token: Logos<'text, Source = str, Extras = ()>,
    {
        let tokens = Token::lexer(text).collect::<Result<Vec<Token>, Token::Error>>();
        tokens.ignoring(Unlexed::NotThisGrammar).map(Whole)
    }

    #[must_use]
    pub fn known<'text>(text: &'text str) -> Whole<Token>
    where
        Token: Logos<'text, Source = str, Extras = ()>,
    {
        Whole(Token::lexer(text).filter_map(|lexed| lexed.ignoring(Unlexed::NotThisGrammar)).collect())
    }

    #[must_use]
    pub fn exactly<const COUNT: usize>(self) -> Option<[Token; COUNT]> {
        <[Token; COUNT]>::try_from(self.0).ignoring(Unlexed::OtherShape)
    }

    #[must_use]
    pub fn only(self) -> Option<Token> {
        self.exactly().map(|[token]| token)
    }
}

impl<Token> IntoIterator for Whole<Token> {
    type Item = Token;
    type IntoIter = vec::IntoIter<Token>;

    fn into_iter(self) -> vec::IntoIter<Token> {
        self.0.into_iter()
    }
}
