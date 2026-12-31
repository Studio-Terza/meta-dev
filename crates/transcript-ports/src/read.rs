mod boundary;

use file_ports::Size;
use store_ports::{Prepared, Statement, Written};

use crate::{Line, ReadTo, SessionId, Step, Stop};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read {
    lines: Vec<Line>,
    steps: Vec<Step>,
    cursor: Size,
}

impl Read {
    pub(crate) fn new(lines: Vec<Line>, steps: Vec<Step>, cursor: Size) -> Read {
        Read { lines, steps, cursor }
    }

    #[must_use]
    pub fn stops(self) -> Vec<Stop> {
        Stop::every(self.lines)
    }

    #[must_use]
    pub fn reached(&self, from: &ReadTo) -> Option<ReadTo> {
        from.moved(self.cursor)
    }

    #[must_use]
    pub fn said(&self) -> Vec<Prepared<Written>> {
        let messages = self.lines.iter().filter_map(|line| match line {
            Line::Said(record) => Some(record.prepared()),
            Line::Fed(_) => None,
        });
        messages.collect()
    }

    pub(crate) fn stepped(&self, session: &SessionId) -> Vec<Prepared<Written>> {
        Step::stored(&self.steps, session)
    }
}
