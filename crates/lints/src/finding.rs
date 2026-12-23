use std::collections::BTreeSet;
use std::ops::RangeInclusive;
use std::sync::Arc;
use std::{fmt, vec};

use claims::Line;
use derive_more::Display;
use file_ports::{Location, Text};
use variant_ports::Meaning;

use crate::rule::Rule;

#[derive(Display, Debug)]
#[display("{path}:{line}: {problem}; {fix}")]
pub struct Finding {
    rule: Rule,
    path: Arc<Location>,
    line: Line,
    problem: Text,
    fix: Text,
}

#[derive(Display, Debug)]
#[display("{_0}:")]
struct Headed(Rule);

#[derive(newtype_derive::Measure, Debug, Default)]
pub struct Findings(Vec<Finding>);

impl Rule {
    pub(crate) fn found(self, path: &Arc<Location>, line: Line, problem: &(impl fmt::Display + Meaning)) -> Finding {
        Finding {
            rule: self,
            path: Arc::clone(path),
            line,
            problem: Text::told(problem),
            fix: Text::told(&problem.meaning()),
        }
    }
}

impl Findings {
    #[must_use]
    pub fn flagging(&self, place: &Location, spans: Option<&[RangeInclusive<Line>]>) -> BTreeSet<Rule> {
        let within = |line: Line| spans.is_none_or(|item| item.iter().any(|span| span.contains(&line)));
        let flagging = self.0.iter().filter(|finding| finding.path.strip_prefix(place).is_ok() && within(finding.line));
        flagging.map(|finding| finding.rule).collect()
    }

    #[must_use]
    pub fn lines(mut self) -> Vec<Text> {
        self.0.sort_by(|earlier, later| {
            (earlier.rule, &earlier.path, earlier.line).cmp(&(later.rule, &later.path, later.line))
        });
        let groups = self.0.chunk_by(|earlier, later| earlier.rule == later.rule);
        let lines = groups.flat_map(|group| {
            let headed = group.first().map(|leading| Text::told(&Headed(leading.rule)));
            headed.into_iter().chain(group.iter().map(Text::told)).collect::<Vec<Text>>()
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
