use file_ports::{Location, Text};
use json_derive::Foreign;
use logos::Logos;

use crate::{Grammar, Unread, Whole};

#[derive(Logos, Clone, Debug, PartialEq, Eq)]
enum Stepped {
    #[regex(
        r"[A-Za-z0-9._-]*[A-Za-z0-9_-][A-Za-z0-9._-]*(/[A-Za-z0-9._-]*[A-Za-z0-9_-][A-Za-z0-9._-]*)*",
        |lexer| Location::from(lexer.slice())
    )]
    Steps(Location),
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct WorkPath(Location);

impl Grammar for WorkPath {
    type Unread = Unread;

    fn parsed(text: &Text) -> Result<WorkPath, Unread> {
        Whole::exactly(text).map(|[Stepped::Steps(steps)]| WorkPath(steps)).ok_or(Unread)
    }
}

impl WorkPath {
    pub fn made<Held>(&self, built: impl FnOnce(&Location) -> Held) -> Held {
        built(&self.0)
    }
}
