mod boundary;

use file_ports::Size;
use store_ports::{Prepared, Statement, Written};

use crate::ended::EndedRow;
use crate::{Authorship, Line, ReadTo, Record, SessionId, Step, Stop, Unrecognised};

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

    pub fn by(&self, author: Authorship) -> impl Iterator<Item = &Record> {
        self.lines.iter().filter_map(move |line| match line {
            Line::Said(record) => record.by(author),
            Line::Fed(_) | Line::Ended(_) | Line::Skipped(_) | Line::Unrecognised(_) => None,
        })
    }

    pub fn unrecognised(&self) -> impl Iterator<Item = &Unrecognised> {
        self.lines.iter().filter_map(|line| match line {
            Line::Unrecognised(unread) => Some(unread),
            Line::Said(_) | Line::Fed(_) | Line::Ended(_) | Line::Skipped(_) => None,
        })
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
            Line::Fed(_) | Line::Ended(_) | Line::Skipped(_) | Line::Unrecognised(_) => None,
        });
        let ended = self.lines.iter().filter_map(|line| match line {
            Line::Ended(task) => Some(EndedRow::new(task.clone()).prepared()),
            Line::Said(_) | Line::Fed(_) | Line::Skipped(_) | Line::Unrecognised(_) => None,
        });
        messages.chain(ended).collect()
    }

    pub(crate) fn stepped(&self, session: &SessionId) -> Vec<Prepared<Written>> {
        Step::stored(&self.steps, session)
    }
}
