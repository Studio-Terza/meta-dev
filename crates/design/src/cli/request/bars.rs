use std::collections::BTreeSet;

use cites::Cites;
use file_ports::Text;
use gh_ports::{Check, PullNumber};
use invariants::Ignoring;
use machine::{Read, Refusal};
use newtype::{Newtype, Wrapping};
use newtype_derive::{Deserialize, Newtype};
use toml_ports::Toml;

use super::ignored::Ignored;
use super::place::{Given, Place};
use super::queue::{Detail, Queue};
use super::spec::{Delta, Missed, Spec};

#[derive(Debug, serde::Deserialize)]
pub struct Viewed {
    body: Cites,
    files: Vec<Changed>,
}

#[derive(Debug, serde::Deserialize)]
struct Changed {
    path: Given,
    additions: Lines,
    deletions: Lines,
}

#[derive(Newtype, Deserialize, Clone, Copy, Debug)]
struct Lines(u32);

#[derive(Debug)]
pub(crate) struct Barred {
    pull: PullNumber,
    viewed: Viewed,
    checks: Vec<Check>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Judgment {
    Clear,
    Signalled { pull: PullNumber, missed: Vec<Missed> },
    Refused { pull: PullNumber, missed: Vec<Missed> },
}

impl Viewed {
    pub fn net(&self, under: &[Given]) -> Delta {
        let within = |file: &&Changed| under.iter().any(|given| file.path.inner().under(given.inner()).is_some());
        let changed = self.files.iter().filter(within);
        Delta::new(changed.map(|file| i64::from(file.additions.0) - i64::from(file.deletions.0)).sum())
    }
}

impl Barred {
    pub fn new(pull: PullNumber, viewed: Viewed, checks: Vec<Check>) -> Barred {
        Barred { pull, viewed, checks }
    }

    pub fn awaited(&self, pull: PullNumber, queue: &Queue) -> Vec<Detail> {
        let cited = self.viewed.body.details().filter(|detail| self.pull == pull && queue.awaits(detail).is_some());
        cited.cloned().collect()
    }

    pub fn reads(barred: &[Barred], folder: &Place) -> Vec<Read> {
        let cited = barred.iter().flat_map(|bars| bars.viewed.body.details());
        let files: BTreeSet<Place> = cited.map(|detail| folder.joined(&Given::new(detail.spec()))).collect();
        files.iter().map(|file| Read::new(file.file())).collect()
    }

    pub fn judged(&self, specs: &[Spec]) -> Judgment {
        let cited = self.viewed.body.details();
        let missed: Vec<Missed> = cited
            .filter_map(|detail| {
                let spec = specs.iter().find(|spec| spec.lane(detail).is_some())?;
                Some(spec.missed(detail, &self.viewed, &self.checks))
            })
            .flatten()
            .collect();
        let unpassed = missed.iter().any(|each| matches!(each, Missed::Unpassed { .. }));
        match (unpassed, missed.is_empty()) {
            (true, _) => Judgment::Refused { pull: self.pull, missed },
            (false, true) => Judgment::Clear,
            (false, false) => Judgment::Signalled { pull: self.pull, missed },
        }
    }

    pub fn specs(read: Vec<Result<Text, Refusal>>) -> Vec<Spec> {
        let texts = read.into_iter().filter_map(|text| text.ignoring(Ignored::Unbarred));
        texts.filter_map(|text| Toml::read(text.read()).ignoring(Ignored::Unbarred)).collect()
    }
}
