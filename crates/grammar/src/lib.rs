#![deny(clippy::wildcard_enum_match_arm)]

pub mod bare;
pub mod day;
pub mod detail;
pub mod git;
pub mod github;
pub mod lines;
pub mod memory;
pub mod model;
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

#[derive(Debug)]
struct Tokens<Token>(Vec<Token>);

impl<'text, Token: Logos<'text, Source = str, Extras = ()>> TryFrom<&'text Text> for Tokens<Token> {
    type Error = Unread;

    fn try_from(text: &'text Text) -> Result<Tokens<Token>, Unread> {
        Token::lexer(text.as_ref()).collect::<Result<Vec<Token>, Token::Error>>().map(Tokens).map_err(|_unlexed| Unread)
    }
}

impl<'text, Token: Logos<'text, Source = str, Extras = ()>> TryFrom<&'text Text> for Prefixed<Token> {
    type Error = Unread;

    fn try_from(text: &'text Text) -> Result<Prefixed<Token>, Unread> {
        let mut lexer = Token::lexer(text.as_ref());
        match (lexer.next(), text.as_ref().get(lexer.span().end..)) {
            (Some(Ok(token)), Some(rest)) => Ok(Prefixed { token, rest: Text::from(rest) }),
            (Some(Ok(_) | Err(_)) | None, _) => Err(Unread),
        }
    }
}

impl Whole {
    fn prefixed<'text, Token>(text: &'text Text) -> Option<Prefixed<Token>>
    where
        Prefixed<Token>: TryFrom<&'text Text>,
    {
        Prefixed::try_from(text).ignoring(Unlexed::NotThisGrammar)
    }

    fn tokens<'text, Token>(text: &'text Text) -> Option<Vec<Token>>
    where
        Tokens<Token>: TryFrom<&'text Text>,
    {
        Tokens::try_from(text).ignoring(Unlexed::NotThisGrammar).map(|lexed| lexed.0)
    }

    fn sole<'text, Token>(text: &'text Text) -> Option<Token>
    where
        Tokens<Token>: TryFrom<&'text Text>,
    {
        let mut tokens = Whole::tokens(text)?.into_iter();
        let only = tokens.next()?;
        tokens.next().is_none().then_some(only)
    }
}
