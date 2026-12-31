mod entry;

use std::convert::Infallible;
use std::str::FromStr;

use file_ports::Size;
use grammar::Spelt;
use invariants::Ignoring;
use json_ports::Text;

use crate::{Ignored, Line, Read};
use entry::Entry;

#[derive(json_derive::Foreign)]
pub(crate) struct Parsed(Vec<Line>);

impl Parsed {
    pub(crate) fn read(self, cursor: Size) -> Read {
        Read::new(self.0, cursor)
    }
}

impl FromStr for Parsed {
    type Err = Infallible;

    fn from_str(complete: &str) -> Result<Parsed, Infallible> {
        let read = Text::lined(complete)?;
        let entries = read.iter().filter_map(|line| Entry::read(line).ignoring(Ignored::Unparsed));
        Ok(Parsed(entries.filter_map(Option::<Line>::from).collect()))
    }
}
