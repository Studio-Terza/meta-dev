use std::cmp::Ordering;
use std::fmt;

use pipeline::Stepping;

use crate::{Authorship, Body, Instant, Line, Record, Skipped, Uuid};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fed {
    placed: Skipped,
    at: Instant,
    text: Body,
}

#[derive(Clone, Debug)]
pub struct Stop {
    said: Record,
    fed: Fed,
}

#[derive(Debug, Default)]
pub(crate) struct Stops {
    last: Option<Record>,
    stops: Vec<Stop>,
}

impl Fed {
    pub(crate) fn new(placed: Skipped, at: Instant, text: Body) -> Fed {
        Fed { placed, at, text }
    }
}

impl Stepping for Stops {
    type Item = Line;

    fn stepped(self, line: Line) -> Stops {
        match line {
            Line::Said(record) => Stops { last: record.by(Authorship::Lead).cloned().or(self.last), ..self },
            Line::Fed(fed) => {
                let stop = self.last.clone().map(|said| Stop { said, fed });
                Stops { stops: self.stops.into_iter().chain(stop).collect(), ..self }
            }
            Line::Ended(_) | Line::Skipped(_) | Line::Unrecognised(_) => self,
        }
    }
}

impl From<Stops> for Vec<Stop> {
    fn from(walked: Stops) -> Vec<Stop> {
        walked.stops
    }
}

impl Stop {
    #[must_use]
    pub fn fed_with(self, marker: &str) -> Option<Stop> {
        self.fed.text.read().contains(marker).then_some(self)
    }

    #[must_use]
    pub fn naming(&self, uuid: &Uuid) -> Option<&Stop> {
        self.fed.text.read().contains(&format!("\n{uuid} ")).then_some(self)
    }

    #[must_use]
    pub fn before<Each: PartialOrd<Instant> + Clone>(&self, history: &[Each]) -> Vec<Each> {
        history.iter().filter(|each| **each < self.fed.at).cloned().collect()
    }
}

impl PartialEq<Instant> for Stop {
    fn eq(&self, at: &Instant) -> bool {
        self.fed.at == *at
    }
}

impl PartialOrd<Instant> for Stop {
    fn partial_cmp(&self, at: &Instant) -> Option<Ordering> {
        self.fed.at.partial_cmp(at)
    }
}

impl fmt::Display for Stop {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.said.fmt(formatter)
    }
}
