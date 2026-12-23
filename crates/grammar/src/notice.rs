use file_ports::Text;
use invariants::Ignoring;
use json_derive::Foreign;
use logos::Logos;

use crate::{Grammar, Unlexed, Unread, Whole};

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
enum Piece {
    #[regex("<task-id>[^<]+</task-id>", |lexer| {
        let closing = lexer.slice().len().saturating_sub("</task-id>".len());
        lexer.slice().get("<task-id>".len()..closing).map(Text::from)
    })]
    Task(Text),
    #[regex("[^<]+")]
    Other,
    #[token("<")]
    Open,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Stem {
    Background(Text),
    Teammate(Named),
    Plain(Text),
}

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
enum Backgrounded {
    #[regex("agent-a[0-9a-f]{16}", |lexer| lexer.slice().get("agent-".len()..).map(Text::from))]
    Id(Text),
}

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
enum Teamed {
    #[regex("agent-a[a-z0-9-]+-[0-9a-f]{16}", |lexer| {
        let hashed = lexer.slice().len().saturating_sub("-0123456789abcdef".len());
        let id = lexer.slice().get("agent-".len()..).map(Text::from);
        let name = lexer.slice().get("agent-a".len()..hashed).map(Text::from);
        id.zip(name).map(|(agent, called)| Named { id: agent, name: called })
    })]
    Named(Named),
}

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
enum Unstepped {
    #[regex("[^/]+", |lexer| Text::from(lexer.slice()), allow_greedy = true)]
    Stem(Text),
}

#[derive(Logos, Clone, Copy, Debug, PartialEq, Eq)]
enum Output {
    #[token("[exited with code")]
    #[token("[killed]")]
    Trailer,
    #[regex(r"[^\[]+")]
    Printed,
    #[token("[")]
    Open,
}

#[derive(Logos, Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Runner {
    #[regex("b.*", allow_greedy = true)]
    Shell,
    #[regex("a.*", allow_greedy = true)]
    Agent,
}

#[derive(Foreign, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Exited;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Named {
    id: Text,
    name: Text,
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct TaskNotice(Text);

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct TaskFile(Stem);

impl Grammar for TaskNotice {
    type Unread = Unread;

    fn parsed(text: &Text) -> Result<TaskNotice, Unread> {
        Piece::lexer(text.as_ref())
            .filter_map(|piece| piece.ignoring(Unlexed::NotThisGrammar))
            .find_map(|piece| match piece {
                Piece::Task(task) => Some(TaskNotice(task)),
                Piece::Other | Piece::Open => None,
            })
            .ok_or(Unread)
    }
}

impl TaskNotice {
    pub fn made<Held>(&self, built: impl FnOnce(&Text) -> Held) -> Held {
        built(&self.0)
    }
}

impl Grammar for Runner {
    type Unread = Unread;

    fn parsed(file: &Text) -> Result<Runner, Unread> {
        Whole::sole(file).ok_or(Unread)
    }
}

impl Grammar for Exited {
    type Unread = Unread;

    fn parsed(printed: &Text) -> Result<Exited, Unread> {
        let mut pieces = Output::lexer(printed.as_ref());
        pieces.any(|piece| piece == Ok(Output::Trailer)).then_some(Exited).ok_or(Unread)
    }
}

impl Grammar for TaskFile {
    type Unread = Unread;

    fn parsed(stem: &Text) -> Result<TaskFile, Unread> {
        let background = Whole::sole(stem).map(|Backgrounded::Id(id)| Stem::Background(id));
        background
            .or_else(|| Whole::sole(stem).map(|Teamed::Named(named)| Stem::Teammate(named)))
            .or_else(|| Whole::sole(stem).map(|Unstepped::Stem(plain)| Stem::Plain(plain)))
            .map(TaskFile)
            .ok_or(Unread)
    }
}

impl TaskFile {
    #[must_use]
    pub fn ids(&self) -> [Option<&Text>; 2] {
        match &self.0 {
            Stem::Background(id) | Stem::Plain(id) => [Some(id), None],
            Stem::Teammate(Named { id, name }) => [Some(id), Some(name)],
        }
    }
}
