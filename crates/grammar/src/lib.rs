#![deny(clippy::wildcard_enum_match_arm)]

pub mod bare;
pub mod day;
pub mod detail;
pub mod git;
pub mod github;
pub mod lines;
pub mod memory;
pub mod notice;
pub mod opening;
pub mod path;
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

use file_ports::Text;
use invariants::Ignoring;
pub use json_ports::{Grammar, Unread};
use logos::Logos;

use unlexed::Unlexed;

#[derive(Debug)]
struct Whole;

#[derive(Debug)]
struct Prefixed<Token> {
    token: Token,
    rest: Text,
}

impl Whole {
    fn prefixed<'text, Token: Logos<'text, Source = str, Extras = ()>>(text: &'text Text) -> Option<Prefixed<Token>> {
        let mut lexer = Token::lexer(text.as_ref());
        let token = lexer.next().and_then(|lexed| lexed.ignoring(Unlexed::NotThisGrammar))?;
        let rest = text.as_ref().get(lexer.span().end..).map(Text::from)?;
        Some(Prefixed { token, rest })
    }

    fn tokens<'text, Token: Logos<'text, Source = str, Extras = ()>>(text: &'text Text) -> Option<Vec<Token>> {
        Token::lexer(text.as_ref()).collect::<Result<Vec<Token>, Token::Error>>().ignoring(Unlexed::NotThisGrammar)
    }

    fn exactly<'text, Token: Logos<'text, Source = str, Extras = ()>, const COUNT: usize>(
        text: &'text Text,
    ) -> Option<[Token; COUNT]> {
        <[Token; COUNT]>::try_from(Whole::tokens(text)?).ignoring(Unlexed::OtherShape)
    }
}
