use std::ops::Range;

use invariants::Ignoring;
use json_derive::Foreign;
use logos::Logos;

use crate::{Grammar, Unlexed, Unread};

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Lexeme<'text> {
    #[token("mcp", priority = 3)]
    Mcp,
    #[token("__")]
    Joint,
    #[token("_")]
    #[token("-")]
    Mark,
    #[regex("[A-Za-z0-9]+", |lexer| lexer.slice())]
    Word(&'text str),
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Served {
    verb: String,
}

impl Served {
    #[must_use]
    pub fn verb(&self) -> &str {
        &self.verb
    }
}

impl<'text> Grammar<'text> for Served {
    type Unread = Unread;

    fn parsed(text: &'text str) -> Result<Served, Unread> {
        let lexed = Lexeme::lexer(text).spanned().map(|(token, span)| token.map(|read| (read, span)));
        let spanned: Vec<(Lexeme<'text>, Range<usize>)> =
            lexed.collect::<Result<_, _>>().ignoring(Unlexed::NotThisGrammar).ok_or(Unread)?;
        let [(Lexeme::Mcp, _), (Lexeme::Joint, _), (Lexeme::Word(_), _), named @ ..] = spanned.as_slice() else {
            return Err(Unread);
        };
        let joint = named.iter().position(|(token, _span)| *token == Lexeme::Joint).ok_or(Unread)?;
        let Some((Lexeme::Word(verb), _span)) = named.get(joint + 1) else { return Err(Unread) };
        Ok(Served { verb: (*verb).to_owned() })
    }
}
