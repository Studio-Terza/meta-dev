use file_ports::{Joint, Text};
use json_derive::Foreign;
use logos::Logos;

use crate::{Grammar, Unread, Whole};

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
enum Piece {
    #[token("https://github.com/")]
    #[token("git@github.com:")]
    Host,
    #[regex("[A-Za-z0-9_-]+", |lexer| Text::from(lexer.slice()))]
    Word(Text),
    #[token(".", |lexer| Text::from(lexer.slice()))]
    Dot(Text),
    #[token(".git", |lexer| Text::from(lexer.slice()))]
    Git(Text),
    #[token("/")]
    Slash,
    #[regex("[ \t\r\n]+")]
    Space,
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Slug {
    pub owner: Text,
    pub name: Text,
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Remote(Slug);

impl Grammar for Slug {
    type Unread = Unread;

    fn parsed(text: &Text) -> Result<Slug, Unread> {
        Whole::tokens(text).and_then(|pieces| Slug::of(&pieces)).ok_or(Unread)
    }
}

impl Grammar for Remote {
    type Unread = Unread;

    fn parsed(text: &Text) -> Result<Remote, Unread> {
        let pieces: Vec<Piece> = Whole::tokens(text).ok_or(Unread)?;
        let [Piece::Host, below @ ..] = pieces.as_slice() else { return Err(Unread) };
        let ([bare @ .., Piece::Git(_), Piece::Space] | [bare @ .., Piece::Git(_) | Piece::Space] | bare) = below;
        Slug::of(bare).map(Remote).ok_or(Unread)
    }
}

impl Slug {
    fn of(pieces: &[Piece]) -> Option<Slug> {
        let named = |each: &Piece| match each {
            Piece::Word(text) | Piece::Dot(text) | Piece::Git(text) => Some(text.clone()),
            Piece::Host | Piece::Slash | Piece::Space => None,
        };
        match pieces {
            [Piece::Word(owner), Piece::Slash, first, rest @ ..] => {
                let name: Vec<Text> = [first].into_iter().chain(rest).map(named).collect::<Option<_>>()?;
                Some(Slug { owner: owner.clone(), name: Joint::Run.joining(name) })
            }
            [..] => None,
        }
    }
}

impl Remote {
    pub fn made<Held>(&self, built: impl FnOnce(&Slug) -> Held) -> Held {
        built(&self.0)
    }
}
