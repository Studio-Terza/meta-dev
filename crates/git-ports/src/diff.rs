use std::convert::Infallible;
use std::fmt;
use std::num::NonZeroU32;
use std::str::FromStr;

use file_ports::Location;
use grammar::Whole;
use invariants::Ignoring;
use json_derive::Foreign;
use logos::Logos;
use pipeline::{Stepping, Walk};

use crate::{Blame, CommitSha, Ignored};

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Diff(Vec<Hunk>);

#[derive(Debug, Default)]
struct Reading {
    path: Option<Location>,
    hunks: Vec<Hunk>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Hunk {
    path: Location,
    range: Range,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    from: NonZeroU32,
    lines: NonZeroU32,
}

#[derive(Logos, json_derive::Foreign, Clone, Debug, PartialEq, Eq)]
#[logos(skip "\n")]
enum Line {
    #[regex("--- a/[^\n]+", |line| line.slice().get(6..).map(Location::from), allow_greedy = true)]
    Base(Location),
    #[token("--- /dev/null", priority = 100)]
    Added,
    #[regex("@@ -[^\n]+", |line| line.slice().get(4..).and_then(Range::based), allow_greedy = true)]
    Hunk(Range),
    #[regex("[^\n]+", allow_greedy = true)]
    Other,
}

#[derive(Logos, json_derive::Foreign, Clone, Copy, Debug, PartialEq, Eq)]
#[logos(skip(" [^\n]*", allow_greedy = true))]
enum Ranged {
    #[regex("[0-9]+", |count| count.slice().parse::<NonZeroU32>().ignoring(Ignored::Unranged))]
    Count(NonZeroU32),
    #[token(",")]
    Comma,
}

impl Range {
    fn based(range: &str) -> Option<Range> {
        match Ranged::lexed(range)?.as_slice() {
            [Ranged::Count(from), Ranged::Comma, Ranged::Count(lines)] => Some(Range { from: *from, lines: *lines }),
            [Ranged::Count(from)] => Some(Range { from: *from, lines: NonZeroU32::MIN }),
            _unranged => None,
        }
    }
}

impl FromStr for Diff {
    type Err = Infallible;

    fn from_str(printed: &str) -> Result<Diff, Infallible> {
        Ok(Diff(Walk::stepped(Reading::default(), Whole::known(printed)).hunks))
    }
}

impl Stepping for Reading {
    type Item = Line;

    fn stepped(self, line: Line) -> Reading {
        match line {
            Line::Base(path) => Reading { path: Some(path), ..self },
            Line::Added => Reading { path: None, ..self },
            Line::Hunk(range) => {
                let hunk = self.path.clone().map(|path| Hunk { path, range });
                Reading { hunks: self.hunks.into_iter().chain(hunk).collect(), ..self }
            }
            Line::Other => self,
        }
    }
}

impl Diff {
    pub fn blames(self, base: CommitSha, directory: &Location) -> impl Iterator<Item = Blame> {
        self.0.into_iter().map(move |Hunk { path, range }| Blame { range, base, path, directory: directory.clone() })
    }
}

impl fmt::Display for Range {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{},+{}", self.from, self.lines)
    }
}
