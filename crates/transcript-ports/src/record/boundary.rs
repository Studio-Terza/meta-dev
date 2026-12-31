mod entry;

use std::convert::Infallible;
use std::str::FromStr;

use file_ports::Size;
use grammar::Spelt;
use invariants::Ignoring;
use json_ports::Text;

use crate::{Ignored, Line, Read, Step};
use entry::Entry;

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

impl FromStr for Parsed {
    type Err = Infallible;

    fn from_str(complete: &str) -> Result<Parsed, Infallible> {
        let read = Text::lined(complete)?;
        let entries: Vec<Entry> =
            read.iter().filter_map(|line| Entry::read(line).ignoring(Ignored::Unparsed)).collect();
        let steps = entries.iter().flat_map(Entry::steps).collect();
        Ok(Parsed { lines: entries.into_iter().filter_map(Option::<Line>::from).collect(), steps })
    }
}
