use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;

use cites::Cites;
use dispatch_ports::Unanswered;
use gh_ports::{CommitSha, Diff, PullNumber};
use git_ports::{Blame, Blamed, Log};
use invariants::Ignoring;

use super::bars::Barred;
use super::ignored::Ignored;
use super::local::Origin;
use super::queue::{Churned, Detail, Queue};

#[derive(Debug)]
pub(crate) struct Measuring {
    areas: BTreeMap<PullNumber, Vec<Detail>>,
    asked: Vec<Asked>,
}

#[derive(Debug)]
pub(crate) struct Traced {
    areas: BTreeMap<PullNumber, Vec<Detail>>,
    changed: BTreeSet<Changed>,
}

#[derive(Debug)]
pub(crate) struct Diffed {
    pull: PullNumber,
    diff: Result<Diff, Unanswered<Infallible>>,
}

#[derive(Debug)]
struct Asked {
    pull: PullNumber,
    blame: Blame,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Changed {
    pull: PullNumber,
    last: CommitSha,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Citing {
    commit: CommitSha,
    area: Detail,
}

#[derive(Debug)]
struct Measured {
    pull: PullNumber,
    areas: Vec<Detail>,
    diff: Diff,
}

impl Diffed {
    pub fn new(pull: PullNumber, diff: Result<Diff, Unanswered<Infallible>>) -> Diffed {
        Diffed { pull, diff }
    }
}

impl Measuring {
    pub fn new(
        barred: &[Barred],
        diffed: Vec<Diffed>,
        queue: &Queue,
        main: Option<CommitSha>,
        origin: &Origin,
    ) -> Measuring {
        let open = |pull: PullNumber| {
            let cited = barred.iter().find(|bars| bars.pull() == pull).map_or_default(Barred::cited);
            let areas: Vec<Detail> = cited.iter().filter_map(|detail| queue.awaiting(detail)).cloned().collect();
            Some(areas).filter(|held| !held.is_empty())
        };
        let measured: Vec<Measured> = diffed
            .into_iter()
            .filter_map(|Diffed { pull, diff }| {
                Some(Measured { pull, areas: open(pull)?, diff: diff.ignoring(Ignored::Unblamed)? })
            })
            .collect();
        let areas = measured.iter().map(|each| (each.pull, each.areas.clone())).collect();
        let asked = main.map_or_default(|base| {
            measured
                .into_iter()
                .flat_map(|Measured { pull, diff, .. }| {
                    origin.blames(diff, base).into_iter().map(move |blame| Asked { pull, blame })
                })
                .collect()
        });
        Measuring { areas, asked }
    }

    pub fn blames(&self) -> Vec<Blame> {
        self.asked.iter().map(|asked| asked.blame.clone()).collect()
    }

    pub fn traced(self, answered: Vec<Result<Blamed, Unanswered<Infallible>>>) -> Traced {
        let Measuring { areas, asked } = self;
        let read = asked
            .into_iter()
            .zip(answered)
            .filter_map(|(each, heard)| Some((each.pull, heard.ignoring(Ignored::Unblamed)?)));
        let changed =
            read.flat_map(|(pull, heard)| heard.into_iter().map(move |last| Changed { pull, last })).collect();
        Traced { areas, changed }
    }
}

impl Traced {
    fn commits(&self) -> BTreeSet<CommitSha> {
        self.changed.iter().map(|line| line.last).collect()
    }

    pub fn logs(&self, origin: &Origin) -> Vec<Log> {
        self.commits().into_iter().map(|commit| origin.log(commit)).collect()
    }

    pub fn churned(self, logged: Vec<Result<Cites, Unanswered<Infallible>>>) -> Vec<Churned> {
        let read = self
            .commits()
            .into_iter()
            .zip(logged)
            .filter_map(|(commit, heard)| Some((commit, heard.ignoring(Ignored::Unblamed)?)));
        let cited: BTreeSet<Citing> = read
            .flat_map(|(commit, cites)| {
                cites.details().map(|area| Citing { commit, area: area.clone() }).collect::<Vec<Citing>>()
            })
            .collect();
        let Traced { areas, changed } = self;
        let churns = |pull: PullNumber, area: &Detail| {
            changed
                .iter()
                .filter(|line| line.pull == pull)
                .any(|line| cited.contains(&Citing { commit: line.last, area: area.clone() }))
        };
        areas
            .into_iter()
            .flat_map(|(pull, held)| held.into_iter().map(move |area| (pull, area)))
            .filter(|(pull, area)| churns(*pull, area))
            .map(|(pull, area)| Churned::new(pull, area))
            .collect()
    }
}
