mod entry;

use std::convert::Infallible;
use std::str::FromStr;

use file_ports::Size;
use grammar::Spelt;
use invariants::Ignoring;
use json_ports::Text;

use crate::{Ignored, Line, Read, Step, Turn, Unrecognised};
use entry::{Closing, Entry};

#[derive(json_derive::Foreign)]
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

impl FromStr for Parsed {
    type Err = Infallible;

    fn from_str(complete: &str) -> Result<Parsed, Infallible> {
        let (lines, blank) = (Text::lined(complete)?, Text::new(String::new()));
        Ok(lines.iter().filter(|line| **line != blank).map(Line::read).collect())
    }
}

impl Line {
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

impl FromStr for Turn {
    type Err = Infallible;

    fn from_str(tail: &str) -> Result<Turn, Infallible> {
        let lines = Text::lined(tail)?;
        let closing = lines
            .iter()
            .rev()
            .map(|line| Entry::read(line).ignoring(Ignored::Unparsed).map_or(Closing::Leaves, |entry| entry.closing()))
            .find(|closing| *closing != Closing::Trails);
        Ok(match closing {
            Some(Closing::Ends) => Turn::Ended,
            Some(Closing::Trails | Closing::Leaves) | None => Turn::Open,
        })
    }
}
