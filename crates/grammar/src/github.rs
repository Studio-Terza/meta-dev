use std::ops::Range;

use invariants::Ignoring;
use json_derive::Foreign;
use logos::Logos;

use crate::{Grammar, Unlexed, Unread};

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Piece {
    #[token("https://github.com/")]
    #[token("git@github.com:")]
    Host,
    #[regex("[A-Za-z0-9_-]+")]
    Word,
    #[token(".")]
    Dot,
    #[token(".git")]
    Git,
    #[token("/")]
    Slash,
    #[regex("[ \t\r\n]+")]
    Space,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Placed {
    piece: Piece,
    span: Range<usize>,
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slug<'text> {
    pub owner: &'text str,
    pub name: &'text str,
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Remote<'text>(Slug<'text>);

impl<'text> Grammar<'text> for Slug<'text> {
    type Unread = Unread;

    fn parsed(text: &'text str) -> Result<Slug<'text>, Unread> {
        Slug::of(text, &Placed::all(text).ok_or(Unread)?).ok_or(Unread)
    }
}

impl<'text> Grammar<'text> for Remote<'text> {
    type Unread = Unread;

    fn parsed(text: &'text str) -> Result<Remote<'text>, Unread> {
        let placed = Placed::all(text).ok_or(Unread)?;
        let (host, rest) = placed.split_first().ok_or(Unread)?;
        let unspaced = match rest {
            [kept @ .., Placed { piece: Piece::Space, .. }] => kept,
            [..] => rest,
        };
        let bare = match unspaced {
            [kept @ .., Placed { piece: Piece::Git, .. }] => kept,
            [..] => unspaced,
        };
        (host.piece == Piece::Host).then(|| Slug::of(text, bare)).flatten().map(Remote).ok_or(Unread)
    }
}

impl<'text> Slug<'text> {
    fn of(text: &'text str, placed: &[Placed]) -> Option<Slug<'text>> {
        let named = |each: &Placed| matches!(each.piece, Piece::Word | Piece::Dot | Piece::Git);
        match placed {
            [Placed { piece: Piece::Word, span: owner }, Placed { piece: Piece::Slash, .. }, name @ ..]
                if name.iter().all(named) =>
            {
                let (first, last) = (name.first()?, name.last()?);
                Some(Slug { owner: text.get(owner.clone())?, name: text.get(first.span.start..last.span.end)? })
            }
            [..] => None,
        }
    }
}

impl<'text> Remote<'text> {
    pub fn made<Held>(&self, built: impl FnOnce(Slug<'text>) -> Held) -> Held {
        built(self.0)
    }
}

impl Placed {
    fn all(text: &str) -> Option<Vec<Placed>> {
        Piece::lexer(text)
            .spanned()
            .map(|(lexed, span)| lexed.map(|piece| Placed { piece, span }))
            .collect::<Result<Vec<Placed>, ()>>()
            .ignoring(Unlexed::NotThisGrammar)
    }
}
