mod boundary;

use std::vec;

use crate::{Cursor, Line, Step};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read {
    lines: Vec<Line>,
    steps: Vec<Step>,
    cursor: Cursor,
}

impl Read {
    pub(crate) fn new(lines: Vec<Line>, steps: Vec<Step>, cursor: Cursor) -> Read {
        Read { lines, steps, cursor }
    }

    pub fn reached<Held>(&self, built: impl FnOnce(Cursor) -> Held) -> Held {
        built(self.cursor)
    }

    #[must_use]
    pub fn lines(&self) -> &[Line] {
        &self.lines
    }

    #[must_use]
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }
}

impl IntoIterator for Read {
    type Item = Line;
    type IntoIter = vec::IntoIter<Line>;

    fn into_iter(self) -> Self::IntoIter {
        self.lines.into_iter()
    }
}
