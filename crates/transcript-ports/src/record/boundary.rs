mod entry;

use std::str::FromStr;

use file_ports::Size;
use grammar::Spelt;
use json_ports::{JsonFailure, Text};

use crate::{Line, Read};
use entry::Entry;

#[derive(json_derive::Foreign)]
pub(crate) struct Parsed(Vec<Line>);

impl Parsed {
    pub(crate) fn read(self, cursor: Size) -> Read {
        Read::new(self.0, cursor)
    }
}

impl FromStr for Parsed {
    type Err = JsonFailure;

    fn from_str(complete: &str) -> Result<Parsed, JsonFailure> {
        let Ok(lines) = Text::lined(complete);
        let read = lines.iter().filter_map(|line| Entry::read(line).map(Option::<Line>::from).transpose());
        Ok(Parsed(read.collect::<Result<_, _>>()?))
    }
}
