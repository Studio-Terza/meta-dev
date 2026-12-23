use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::ops::RangeInclusive;
use std::sync::Arc;

use claims::Line;
use derive_more::Display;
use file_ports::{Location, Text};
use pipeline::Measure;
use variant_ports::Meaning;

use crate::rule::Rule;

#[derive(Display, Debug, PartialEq, Eq, PartialOrd, Ord)]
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
pub struct Findings(BTreeMap<Rule, BTreeSet<Finding>>);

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
        let every = self.0.values().flatten();
        let flagging = every.filter(|finding| finding.path.strip_prefix(place).is_ok() && within(finding.line));
        flagging.map(|finding| finding.rule).collect()
    }

    #[must_use]
    pub fn lines(&self) -> Vec<Text> {
        let groups = self.0.iter();
        let lines = groups
            .flat_map(|(rule, group)| [Text::told(&Headed(*rule))].into_iter().chain(group.iter().map(Text::told)));
        lines.collect()
    }
}

impl FromIterator<Finding> for Findings {
    fn from_iter<Found: IntoIterator<Item = Finding>>(found: Found) -> Findings {
        let single = |finding: Finding| BTreeMap::from([(finding.rule, BTreeSet::from([finding]))]);
        Findings(Measure::total(found.into_iter().map(single)))
    }
}
