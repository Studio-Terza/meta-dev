mod entry;

use file_ports::Size;
use grammar::Spelt;
use invariants::Ignoring;
use json_ports::Text;

use crate::{Ignored, Line, Read, Step, Turn, Unrecognised};
use entry::{Closing, Entry};

pub(crate) struct Parsed {
    lines: Vec<Line>,
    steps: Vec<Step>,
}

impl Parsed {
    pub(crate) fn read(self, cursor: Size) -> Read {
        Read::new(self.lines, self.steps, cursor)
    }
}

struct Entered {
    line: Option<Line>,
    steps: Vec<Step>,
}

impl FromIterator<Entered> for Parsed {
    fn from_iter<Each: IntoIterator<Item = Entered>>(entered: Each) -> Parsed {
        let read: Vec<Entered> = entered.into_iter().collect();
        let lines = read.iter().filter_map(|each| each.line.clone()).collect();
        let steps = read.into_iter().flat_map(|each| each.steps).collect();
        Parsed { lines, steps }
    }
}

impl Line {
    pub(crate) fn parsed(complete: &str) -> Parsed {
        let Ok(lines) = Text::lined(complete);
        lines.iter().filter(|line| **line != Text::default()).map(Line::read).collect()
    }

    fn read(line: &Text) -> Entered {
        Entry::read(line).ignoring(Ignored::Unparsed).map_or_else(
            || Entered { line: Some(Line::Unrecognised(Unrecognised::unreadable())), steps: Vec::new() },
            |entry| {
                let steps = entry.steps();
                Entered { line: Option::<Line>::from(entry), steps }
            },
        )
    }
}

impl From<&str> for Turn {
    fn from(tail: &str) -> Turn {
        let Ok(lines) = Text::lined(tail);
        let closing = lines
            .iter()
            .rev()
            .map(|line| Entry::read(line).ignoring(Ignored::Unparsed).map_or(Closing::Leaves, |entry| entry.closing()))
            .find(|closing| *closing != Closing::Trails);
        match closing {
            Some(Closing::Ends) => Turn::Ended,
            Some(Closing::Trails | Closing::Leaves) | None => Turn::Open,
        }
    }
}
