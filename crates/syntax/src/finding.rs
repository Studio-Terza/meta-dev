use std::collections::BTreeSet;
use std::ops::RangeInclusive;
use std::sync::Arc;
use std::{fmt, vec};

use file_ports::{Location, Text};
use newtype_derive::{Deserialize, Display, Newtype, Serialize};
use number_ports::Count;
use proc_macro2::Span;
use syn::spanned::Spanned;
use variant_ports::Meaning;

use crate::rule::Rule;

#[derive(Newtype, Display, Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Line(Count);

#[derive(Debug)]
pub(crate) struct Found {
    line: Line,
    problem: Text,
    fix: Text,
}

impl Line {
    pub(crate) fn found(self, problem: &(impl fmt::Display + Meaning)) -> Found {
        Found { line: self, problem: Text::told(problem), fix: Text::told(&problem.meaning()) }
    }
}

impl From<Span> for Line {
    fn from(span: Span) -> Line {
        Line(Count::new(span.start().line))
    }
}

impl Line {
    pub(crate) fn of(node: &impl Spanned) -> Line {
        Line::from(node.span())
    }

    pub(crate) fn spanning(span: Span) -> RangeInclusive<Line> {
        Line::from(span)..=Line(Count::new(span.end().line))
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

    pub(crate) fn lines(mut self) -> Vec<Text> {
        self.0.sort_by(|earlier, later| {
            (earlier.rule, &earlier.path, earlier.found.line).cmp(&(later.rule, &later.path, later.found.line))
        });
        let groups = self.0.chunk_by(|earlier, later| earlier.rule == later.rule);
        let lines = groups.flat_map(|group| {
            let headed = group.first().map(|leading| Text::told(&format_args!("{}:", leading.rule)));
            let listed = group.iter().map(|finding| {
                let Found { line, problem, fix } = &finding.found;
                Text::told(&format_args!("{}:{line}: {problem}; {fix}", finding.path))
            });
            headed.into_iter().chain(listed).collect::<Vec<Text>>()
        });
        lines.collect()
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
