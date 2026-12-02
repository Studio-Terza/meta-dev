use derive::Foreign;
use logos::Logos;

use crate::{Grammar, Whole};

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
    fn read(line: &'text str) -> Option<Bound<'text>> {
        Whole::exactly(line).map(|[bound]: [Bound<'text>; 1]| bound)
    }
}

impl<'text> Grammar<'text> for Envelope<'text> {
    fn read(line: &'text str) -> Option<Envelope<'text>> {
        match Whole::tokens(line)?.as_slice() {
            [Tag::Sender(sender), Tag::Attributes] => Some(Envelope::Opens(sender)),
            [Tag::Closing] => Some(Envelope::Closes),
            _ => None,
        }
    }
}
