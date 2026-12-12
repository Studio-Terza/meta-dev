use json_derive::Foreign;
use logos::Logos;

use crate::{Grammar, Unread, Whole};

#[derive(Logos, Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound<'text> {
    #[regex(r"Worktree: /[^\n]*", |lexer| lexer.slice().get(Bound::WORKTREE.len()..), allow_greedy = true)]
    Worktree(&'text str),
    #[regex(r"Shared: /[^\n]*", |lexer| lexer.slice().get(Bound::SHARED.len()..), allow_greedy = true)]
    Shared(&'text str),
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Tag<'text> {
    #[regex(r#"<teammate-message teammate_id="[^"\n]*"#, |lexer| lexer.slice().get(Envelope::OPENING.len()..))]
    Sender(&'text str),
    #[regex(r#""( [^\n]*)?>"#, allow_greedy = true)]
    Attributes,
    #[token("</teammate-message>")]
    Closing,
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Envelope<'text> {
    Opens(&'text str),
    Closes,
}

impl Bound<'_> {
    const WORKTREE: &'static str = "Worktree: ";
    const SHARED: &'static str = "Shared: ";
}

impl Envelope<'_> {
    const OPENING: &'static str = "<teammate-message teammate_id=\"";
}

impl<'text> Grammar<'text> for Bound<'text> {
    type Unread = Unread;

    fn parsed(line: &'text str) -> Result<Bound<'text>, Unread> {
        Whole::exactly(line).map(|[bound]: [Bound<'text>; 1]| bound).ok_or(Unread)
    }
}

impl<'text> Grammar<'text> for Envelope<'text> {
    type Unread = Unread;

    fn parsed(line: &'text str) -> Result<Envelope<'text>, Unread> {
        match Whole::tokens(line).ok_or(Unread)?.as_slice() {
            [Tag::Sender(sender), Tag::Attributes] => Ok(Envelope::Opens(sender)),
            [Tag::Closing] => Ok(Envelope::Closes),
            _ => Err(Unread),
        }
    }
}
