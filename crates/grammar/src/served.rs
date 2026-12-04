use std::ops::Range;

use derive::Foreign;
use invariants::Ignoring;
use logos::Logos;

use crate::{Grammar, Unlexed};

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
    fn read(text: &'text str) -> Option<Served> {
        let lexed = Lexeme::lexer(text).spanned().map(|(token, span)| token.map(|read| (read, span)));
        let spanned: Vec<(Lexeme<'text>, Range<usize>)> =
            lexed.collect::<Result<_, _>>().ignoring(Unlexed::NotThisGrammar)?;
        let [(Lexeme::Mcp, _), (Lexeme::Joint, _), (Lexeme::Word(_), _), named @ ..] = spanned.as_slice() else {
            return None;
        };
        let joint = named.iter().position(|(token, _span)| *token == Lexeme::Joint)?;
        let Some((Lexeme::Word(verb), _span)) = named.get(joint + 1) else { return None };
        Some(Served { verb: (*verb).to_owned() })
    }
}
