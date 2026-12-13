use invariants::Ignoring;
use json_derive::Foreign;
use logos::{Lexer, Logos};

use crate::{Grammar, Unlexed, Unread, Whole};

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Piece<'text> {
    #[regex("<task-id>[^<]+</task-id>", Piece::inner)]
    Task(&'text str),
    #[regex("[^<]+")]
    Other,
    #[token("<")]
    Open,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stem<'text> {
    Background(&'text str),
    Teammate(Named<'text>),
    Plain(&'text str),
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Backgrounded<'text> {
    #[regex("agent-a[0-9a-f]{16}", |lexer| lexer.slice().get(Stem::AGENT..))]
    Id(&'text str),
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Teamed<'text> {
    #[regex("agent-a[a-z0-9-]+-[0-9a-f]{16}", Stem::teammate)]
    Named(Named<'text>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Named<'text> {
    id: &'text str,
    name: &'text str,
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct TaskNotice<'text>(&'text str);

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct TaskFile<'text>(Stem<'text>);

impl<'text> Piece<'text> {
    const OPEN: usize = "<task-id>".len();
    const CLOSE: usize = "</task-id>".len();

    fn inner(lexer: &Lexer<'text, Piece<'text>>) -> Option<&'text str> {
        let slice = lexer.slice();
        slice.get(Self::OPEN..slice.len().saturating_sub(Self::CLOSE))
    }
}

impl<'text> Stem<'text> {
    const AGENT: usize = "agent-".len();
    const NAMED: usize = "agent-a".len();
    const HASH: usize = "-0123456789abcdef".len();

    const DIRECTORY: char = '/';

    fn of(stem: &'text str) -> Option<Stem<'text>> {
        let background =
            Whole::exactly(stem).map(|[Backgrounded::Id(id)]: [Backgrounded<'text>; 1]| Stem::Background(id));
        background
            .or_else(|| Whole::exactly(stem).map(|[Teamed::Named(named)]: [Teamed<'text>; 1]| Stem::Teammate(named)))
            .or_else(|| {
                Some(stem).filter(|plain| !plain.is_empty() && !plain.contains(Stem::DIRECTORY)).map(Stem::Plain)
            })
    }

    fn teammate(lexer: &Lexer<'text, Teamed<'text>>) -> Option<Named<'text>> {
        let slice = lexer.slice();
        let id = slice.get(Self::AGENT..)?;
        let name = slice.get(Self::NAMED..slice.len().saturating_sub(Self::HASH))?;
        Some(Named { id, name })
    }
}

impl<'text> Grammar<'text> for TaskNotice<'text> {
    type Unread = Unread;

    fn parsed(text: &'text str) -> Result<TaskNotice<'text>, Unread> {
        Piece::lexer(text)
            .filter_map(|piece| piece.ignoring(Unlexed::NotThisGrammar))
            .find_map(|piece| match piece {
                Piece::Task(task) => Some(TaskNotice(task)),
                Piece::Other | Piece::Open => None,
            })
            .ok_or(Unread)
    }
}

impl<'text> TaskNotice<'text> {
    pub fn made<Held>(&self, built: impl FnOnce(&'text str) -> Held) -> Held {
        built(self.0)
    }
}

impl<'text> Grammar<'text> for TaskFile<'text> {
    type Unread = Unread;

    fn parsed(stem: &'text str) -> Result<TaskFile<'text>, Unread> {
        Stem::of(stem).map(TaskFile).ok_or(Unread)
    }
}

impl<'text> TaskFile<'text> {
    #[must_use]
    pub fn ids(&self) -> [Option<&'text str>; 2] {
        match self.0 {
            Stem::Background(id) | Stem::Plain(id) => [Some(id), None],
            Stem::Teammate(Named { id, name }) => [Some(id), Some(name)],
        }
    }
}
