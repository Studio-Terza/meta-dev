#![deny(clippy::wildcard_enum_match_arm)]

pub mod lines;
pub mod shell;
mod unlexed;

use std::str::FromStr;

use invariants::Ignoring;
pub use json_ports::{Grammar, Unread};
use logos::Logos;

use unlexed::Unlexed;

#[derive(Debug)]
pub struct Whole;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Prefixed<'text, Token> {
    pub token: Token,
    pub rest: &'text str,
}

impl Whole {
    #[must_use]
    pub fn first<'text, Token: Logos<'text, Source = str, Extras = ()>>(text: &'text str) -> Option<Token> {
        Whole::prefixed(text).map(|prefixed| prefixed.token)
    }

    #[must_use]
    pub(crate) fn prefixed<'text, Token: Logos<'text, Source = str, Extras = ()>>(
        text: &'text str,
    ) -> Option<Prefixed<'text, Token>> {
        let mut lexer = Token::lexer(text);
        let token = lexer.next().and_then(|lexed| lexed.ignoring(Unlexed::NotThisGrammar))?;
        Some(Prefixed { token, rest: text.get(lexer.span().end..)? })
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
