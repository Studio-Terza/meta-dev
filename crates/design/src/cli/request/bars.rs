use std::collections::BTreeSet;

use file_ports::Text;
use gh_ports::{Check, CheckName, PullNumber, State as Bucket, Viewed};
use grammar::Grammar;
use grammar::spec_line::SpecLine;
use invariants::Ignoring;
use machine::Refusal;
use toml_ports::Toml;

use super::ignored::Ignored;
use super::place::Given;
use super::queue::Detail;
use super::spec::{Missed, Spec};

#[derive(Debug)]
pub(crate) struct Barred {
    pull: PullNumber,
    viewed: Viewed,
    passed: Vec<CheckName>,
    cited: Vec<Detail>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Misses {
    pub pull: PullNumber,
    pub missed: Vec<Missed>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Judgment {
    Clear,
    Signalled(Vec<Missed>),
    Refused(Vec<Missed>),
}

impl Barred {
    pub fn new(pull: PullNumber, viewed: Viewed, checks: &[Check]) -> Barred {
        let green = checks.iter().filter(|check| check.state() == Bucket::Passed);
        let passed = green.map(|check| check.made(CheckName::clone)).collect();
        let first = viewed.made(|_head, body| body.summary()).unwrap_or_default();
        let cited = SpecLine::read(&first)
            .map_or_default(|line| line.cited().iter().copied().map(|cited| cited.made()).collect());
        Barred { pull, viewed, passed, cited }
    }

    pub fn made<Held>(&self, built: impl FnOnce(PullNumber) -> Held) -> Held {
        built(self.pull)
    }

    pub fn cited(&self) -> &[Detail] {
        &self.cited
    }

    pub fn files(&self) -> BTreeSet<Given> {
        self.cited.iter().map(|detail| detail.made(|project, _number| Given::default().spec(project))).collect()
    }

    pub fn judged(&self, specs: &[Spec]) -> Judgment {
        let entries =
            self.cited.iter().filter_map(|detail| specs.iter().find_map(|spec| spec.entry(detail)).zip(Some(detail)));
        let missed: Vec<Missed> =
            entries.flat_map(|(entry, detail)| entry.missed(detail, &self.viewed, &self.passed)).collect();
        match (missed.iter().find_map(Missed::unpassed), missed.is_empty()) {
            (Some(_unpassed), _) => Judgment::Refused(missed),
            (None, true) => Judgment::Clear,
            (None, false) => Judgment::Signalled(missed),
        }
    }

    pub fn specs(read: Vec<Result<Text, Refusal>>) -> Vec<Spec> {
        let texts = read.into_iter().filter_map(|text| text.ignoring(Ignored::Unbarred));
        texts.filter_map(|text| Toml::read(text.read()).ignoring(Ignored::Unbarred)).collect()
    }
}
