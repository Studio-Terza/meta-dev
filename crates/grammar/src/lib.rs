#![deny(clippy::wildcard_enum_match_arm)]

pub mod bare;
pub mod bound;
pub mod day;
pub mod detail;
pub mod git;
pub mod github;
pub mod lines;
pub mod memory;
pub mod mutant;
pub mod notice;
pub mod opening;
pub mod prose;
pub mod report;
pub mod repository;
pub mod served;
pub mod shell;
pub mod span;
pub mod spec_line;
pub mod stamp;
pub mod test_log;
mod unlexed;

use invariants::Ignoring;
use json_ports::{Foreign, Provenance};
use logos::Logos;

use unlexed::Unlexed;

pub trait Grammar<'text>: Sized + Provenance<Origin = Foreign> {
    fn read(text: &'text str) -> Option<Self>;
}

#[derive(Debug)]
struct Whole;

#[derive(Debug)]
struct Prefixed<'text, Token> {
    token: Token,
    rest: &'text str,
}

impl Whole {
    fn prefixed<'text, Token: Logos<'text, Source = str, Extras = ()> + Copy>(
        text: &'text str,
    ) -> Option<Prefixed<'text, Token>> {
        let mut lexer = Token::lexer(text);
        let first = lexer.next().and_then(|lexed| lexed.ignoring(Unlexed::NotThisGrammar))?;
        let rest = text.get(lexer.span().end..)?;
        Some(Prefixed { token: first, rest })
    }

    fn tokens<'text, Token: Logos<'text, Source = str, Extras = ()>>(text: &'text str) -> Option<Vec<Token>> {
        Token::lexer(text).collect::<Result<Vec<Token>, Token::Error>>().ignoring(Unlexed::NotThisGrammar)
    }

    fn exactly<'text, Token: Logos<'text, Source = str, Extras = ()>, const COUNT: usize>(
        text: &'text str,
    ) -> Option<[Token; COUNT]> {
        <[Token; COUNT]>::try_from(Whole::tokens(text)?).ignoring(Unlexed::OtherShape)
    }
}
