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

impl Bound<'_> {
    const WORKTREE: &'static str = "Worktree: ";
    const SHARED: &'static str = "Shared: ";
}

impl<'text> Grammar<'text> for Bound<'text> {
    fn read(line: &'text str) -> Option<Bound<'text>> {
        Whole::exactly(line).map(|[bound]: [Bound<'text>; 1]| bound)
    }
}
