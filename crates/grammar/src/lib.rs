#![deny(clippy::wildcard_enum_match_arm)]

pub mod lines;
pub mod shell;
mod unlexed;

use std::str::FromStr;

use invariants::Ignoring;
pub use json_ports::{Grammar, Listing, Unread};
use logos::Logos;

use unlexed::Unlexed;

#[derive(Debug)]
pub struct Whole;

impl Whole {
    #[must_use]
    pub(crate) fn opening<'text, Token: Logos<'text, Source = str, Extras = ()>>(text: &'text str) -> Option<Token> {
        Token::lexer(text).next()?.ignoring(Unlexed::NotThisGrammar)
    }

    #[must_use]
    pub(crate) fn after<'text, Token: Logos<'text, Source = str, Extras = ()>>(text: &'text str) -> Option<&'text str> {
        let mut lexer = Token::lexer(text);
        lexer.next()?.ignoring(Unlexed::NotThisGrammar).and_then(|_opening| text.get(lexer.span().end..))
    }

    #[must_use]
    pub fn tokens<'text, Token: Logos<'text, Source = str, Extras = ()>>(text: &'text str) -> Option<Vec<Token>> {
        Token::lexer(text).collect::<Result<Vec<Token>, Token::Error>>().ignoring(Unlexed::NotThisGrammar)
    }

    #[must_use]
    pub fn exactly<'text, Token: Logos<'text, Source = str, Extras = ()>, const COUNT: usize>(
        text: &'text str,
    ) -> Option<[Token; COUNT]> {
        <[Token; COUNT]>::try_from(Whole::tokens(text)?).ignoring(Unlexed::OtherShape)
    }

    pub fn known<'text, Token: Logos<'text, Source = str, Extras = ()>>(
        text: &'text str,
    ) -> impl Iterator<Item = Token> {
        Token::lexer(text).filter_map(|lexed| lexed.ignoring(Unlexed::NotThisGrammar))
    }

    #[must_use]
    pub fn spelled<Spelled: FromStr>(slice: &str) -> Option<Spelled> {
        slice.parse::<Spelled>().ignoring(Unlexed::Refused)
    }
}
