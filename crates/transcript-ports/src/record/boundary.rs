mod entry;

use crate::lossy_text::LossyText;
use grammar::lines::Lines;
use invariants::Ignoring;
use json_ports::{Document, JsonFailure};

use crate::{Cursor, Ignored, Line, Read, Step, Turn, Unrecognised};
use entry::{Closing, Entry};

pub(crate) struct Parsed {
    lines: Vec<Line>,
    steps: Vec<Step>,
}

impl Parsed {
    pub(crate) fn read(self, cursor: Cursor) -> Read {
        Read::new(self.lines, self.steps, cursor)
    }
}

struct Entered {
    line: Option<Line>,
    steps: Vec<Step>,
}

impl FromIterator<Entered> for Parsed {
    fn from_iter<Each: IntoIterator<Item = Entered>>(entered: Each) -> Parsed {
        let empty = Parsed { lines: Vec::new(), steps: Vec::new() };
        entered.into_iter().fold(empty, |mut parsed, Entered { line, steps }| {
            parsed.lines.extend(line);
            parsed.steps.extend(steps);
            parsed
        })
    }
}

impl Line {
    pub(crate) fn parsed(complete: &[u8]) -> Parsed {
        Lines::from(LossyText::from(complete).as_ref())
            .into_iter()
            .filter(|line| line.chars().next().is_some())
            .map(|line| Line::read(&line))
            .collect()
    }

    fn read(line: &str) -> Entered {
        Entry::lexed(line).ignoring(Ignored::Unparsed).map_or_else(
            || Entered { line: Some(Line::Unrecognised(Unrecognised::unreadable())), steps: Vec::new() },
            |entry| {
                let steps = entry.steps();
                Entered { line: Option::<Line>::from(entry), steps }
            },
        )
    }
}

impl Entry {
    fn lexed(line: &str) -> Result<Entry, JsonFailure> {
        Document::read(line).and_then(|document| Entry::read(document.object()))
    }
}

impl From<&str> for Turn {
    fn from(tail: &str) -> Turn {
        let closing = Lines::from(tail)
            .into_iter()
            .rev()
            .map(|line| {
                Entry::lexed(&line).ignoring(Ignored::Unparsed).map_or(Closing::Leaves, |entry| entry.closing())
            })
            .find(|closing| *closing != Closing::Trails);
        match closing {
            Some(Closing::Ends) => Turn::Ended,
            Some(Closing::Trails | Closing::Leaves) | None => Turn::Open,
        }
    }
}
