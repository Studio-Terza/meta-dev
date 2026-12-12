use std::collections::BTreeSet;

use file_ports::Text;
use gh_ports::{Check, CheckName, PullNumber, State as Bucket, Viewed};
use grammar::Grammar;
use grammar::lines::Lines;
use grammar::spec_line::SpecLine;
use machine::{File, Read, Refusal};
use newtype::Wrapping;
use toml_ports::Toml;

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

#[derive(newtype::Ours, serde::Serialize, Clone, Debug, PartialEq, Eq, thiserror::Error)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Unbarred {
    #[error(
        "the spec file {spec} cannot be read, so the bars of the details it holds judge nothing",
        spec = .0.inner().display()
    )]
    Unread(Given),
    #[error(
        "the spec file {spec} does not read as the typed spec model, so the bars of its details judge nothing",
        spec = .0.inner().display()
    )]
    Untyped(Given),
}

impl Unbarred {
    pub fn spec(&self) -> &Given {
        match self {
            Unbarred::Unread(spec) | Unbarred::Untyped(spec) => spec,
        }
    }
}

impl Barred {
    pub fn new(pull: PullNumber, viewed: Viewed, checks: &[Check]) -> Barred {
        let green = checks.iter().filter(|check| check.state() == Bucket::Passed);
        let passed = green.map(|check| check.name().clone()).collect();
        let first = Lines::from(viewed.body().inner().as_str()).into_iter().next().unwrap_or_default();
        let cited =
            SpecLine::read(&first).map_or_default(|line| line.cited().iter().copied().map(Detail::from).collect());
        Barred { pull, viewed, passed, cited }
    }

    pub fn pull(&self) -> PullNumber {
        self.pull
    }

    pub fn files(&self) -> BTreeSet<Given> {
        self.cited.iter().map(|detail| Given::default().spec(detail.project())).collect()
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

    pub fn specs(asked: &[Read], read: Vec<Result<Text, Refusal>>) -> Result<Vec<Spec>, Unbarred> {
        let unanswered: Option<Given> =
            asked.get(read.len()..).unwrap_or_default().first().map(|Read(file)| Given::new(file.inner().clone()));
        let paired = asked.iter().zip(read).map(|(Read(file), text)| Barred::read(file, text));
        match unanswered {
            Some(spec) => Err(Unbarred::Unread(spec)),
            None => paired.collect(),
        }
    }

    fn read(file: &File, read: Result<Text, Refusal>) -> Result<Spec, Unbarred> {
        let spec = Given::new(file.inner().clone());
        match read {
            Ok(text) => Toml::read(text.read()).map_err(|_untyped| Unbarred::Untyped(spec)),
            Err(_refused) => Err(Unbarred::Unread(spec)),
        }
    }
}
