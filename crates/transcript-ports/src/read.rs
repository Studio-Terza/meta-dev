mod boundary;

use file_ports::Size;
use store_ports::{ColumnFailure, Prepared, Statement, Written};

use crate::{Line, ReadTo, Stop};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read {
    lines: Vec<Line>,
    cursor: Size,
}

impl Read {
    pub(crate) fn new(lines: Vec<Line>, cursor: Size) -> Read {
        Read { lines, cursor }
    }

    #[must_use]
    pub fn stops(self) -> Vec<Stop> {
        Stop::every(self.lines)
    }

    #[must_use]
    pub fn reached(&self, from: &ReadTo) -> Option<ReadTo> {
        from.moved(self.cursor)
    }

    pub fn said(&self) -> Result<Vec<Prepared<Written>>, ColumnFailure> {
        let messages = self.lines.iter().filter_map(|line| match line {
            Line::Said(record) => Some(record.prepared()),
            Line::Fed(_) => None,
        });
        messages.collect()
    }
}
