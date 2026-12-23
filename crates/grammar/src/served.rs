use file_ports::Text;
use json_derive::Foreign;
use logos::Logos;

use crate::{Grammar, Unread, Whole};

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
enum Lexeme {
    #[token("mcp", priority = 3)]
    Mcp,
    #[token("__")]
    Joint,
    #[token("_")]
    #[token("-")]
    Mark,
    #[regex("[A-Za-z0-9]+", |lexer| Text::from(lexer.slice()))]
    Word(Text),
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Served {
    verb: Text,
}

impl Served {
    pub fn made<Held>(&self, built: impl FnOnce(&Text) -> Held) -> Held {
        built(&self.verb)
    }
}

impl Grammar for Served {
    type Unread = Unread;

    fn parsed(text: &Text) -> Result<Served, Unread> {
        let lexed = Whole::tokens(text).ok_or(Unread)?;
        let [Lexeme::Mcp, Lexeme::Joint, Lexeme::Word(_), named @ ..] = lexed.as_slice() else {
            return Err(Unread);
        };
        match named.iter().skip_while(|token| **token != Lexeme::Joint).nth(1) {
            Some(Lexeme::Word(verb)) => Ok(Served { verb: verb.clone() }),
            Some(Lexeme::Mcp | Lexeme::Joint | Lexeme::Mark) | None => Err(Unread),
        }
    }
}
