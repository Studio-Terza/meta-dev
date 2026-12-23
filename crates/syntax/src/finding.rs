use std::collections::BTreeSet;
use std::io::{self, Write};
use std::ops::RangeInclusive;
use std::sync::Arc;
use std::{fmt, vec};

use file_ports::Location;
use newtype_derive::{Deserialize, Display, Newtype, Serialize};
use proc_macro2::Span;
use variant_ports::Meaning;

use crate::rule::Rule;
use crate::verdict::Verdict;

#[derive(Newtype, Display, Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Line(usize);

#[derive(Debug)]
pub(crate) struct Found {
    line: Line,
    problem: String,
    fix: String,
}

impl Line {
    pub(crate) fn found(self, problem: &(impl fmt::Display + Meaning)) -> Found {
        Found { line: self, problem: problem.to_string(), fix: problem.meaning().to_string() }
    }
}

impl From<Span> for Line {
    fn from(span: Span) -> Line {
        Line(span.start().line)
    }
}

impl Found {
    pub(crate) fn in_file(self, rule: Rule, path: &Arc<Location>) -> Finding {
        Finding { rule, path: Arc::clone(path), found: self }
    }
}

#[derive(Debug)]
pub(crate) struct Finding {
    rule: Rule,
    path: Arc<Location>,
    found: Found,
}

#[derive(newtype_derive::Measure, Debug, Default)]
pub(crate) struct Findings(Vec<Finding>);

impl Findings {
    pub(crate) fn flagging(&self, place: &Location, spans: Option<&[RangeInclusive<Line>]>) -> BTreeSet<Rule> {
        let within = |line: Line| spans.is_none_or(|item| item.iter().any(|span| span.contains(&line)));
        let flagging =
            self.0.iter().filter(|finding| finding.path.strip_prefix(place).is_ok() && within(finding.found.line));
        flagging.map(|finding| finding.rule).collect()
    }

    pub(crate) fn written(mut self, err: &mut impl Write) -> io::Result<Verdict> {
        self.0.sort_by(|earlier, later| {
            (earlier.rule, &earlier.path, earlier.found.line).cmp(&(later.rule, &later.path, later.found.line))
        });
        let groups = self.0.chunk_by(|earlier, later| earlier.rule == later.rule);
        let lines = groups.flat_map(|group| {
            let headed = group.first().map(|leading| format!("{}:", leading.rule));
            let listed = group.iter().map(|finding| {
                let Found { line, problem, fix } = &finding.found;
                format!("{}:{line}: {problem}; {fix}", finding.path.display())
            });
            headed.into_iter().chain(listed).collect::<Vec<String>>()
        });
        lines.map(|line| writeln!(err, "{line}")).find(Result::is_err).transpose()?;
        Ok(if self.0.is_empty() { Verdict::Clean } else { Verdict::Violations })
    }
}

impl FromIterator<Finding> for Findings {
    fn from_iter<Found: IntoIterator<Item = Finding>>(found: Found) -> Findings {
        Findings(found.into_iter().collect())
    }
}

impl IntoIterator for Findings {
    type Item = Finding;
    type IntoIter = vec::IntoIter<Finding>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}
