use json_derive::Foreign;
use logos::Logos;

use crate::{Grammar, Unread, Whole};

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Stepped<'text> {
    #[regex(
        r"[A-Za-z0-9._-]*[A-Za-z0-9_-][A-Za-z0-9._-]*(/[A-Za-z0-9._-]*[A-Za-z0-9_-][A-Za-z0-9._-]*)*",
        |lexer| lexer.slice()
    )]
    Steps(&'text str),
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct WorkPath<'text>(&'text str);

impl<'text> Grammar<'text> for WorkPath<'text> {
    type Unread = Unread;

    fn parsed(text: &'text str) -> Result<WorkPath<'text>, Unread> {
        Whole::exactly(text).map(|[Stepped::Steps(steps)]: [Stepped<'text>; 1]| WorkPath(steps)).ok_or(Unread)
    }
}

impl<'text> WorkPath<'text> {
    pub fn made<Held>(&self, built: impl FnOnce(&'text str) -> Held) -> Held {
        built(self.0)
    }
}
