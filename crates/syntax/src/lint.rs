use std::fmt;

use file_ports::{Line, Location};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Found {
    path: Location,
    line: Line,
    said: String,
}

impl Found {
    pub(crate) fn at(path: &Location, line: Line, said: impl fmt::Display) -> Found {
        Found { path: path.clone(), line, said: said.to_string() }
    }
}

impl fmt::Display for Found {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "{}:{}: {}", self.path.display(), self.line, self.said)
    }
}
