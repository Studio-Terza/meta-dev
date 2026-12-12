use std::collections::{BTreeMap, BTreeSet};
use std::convert::Infallible;

use dispatch_ports::Unanswered;
use file_ports::Location;
use gh_ports::{CommitSha, Diff, PullNumber};
use git_ports::{Blame, Blamed, Log, Logged};
use grammar::detail::Cited;
use grammar::repository::SpecTrailer;
use invariants::Ignoring;

use super::bars::Barred;
use super::ignored::Ignored;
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
    pub pull: PullNumber,
    pub diff: Result<Diff, Unanswered<Infallible>>,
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

impl Measuring {
    pub fn new(
        barred: &[Barred],
        diffed: Vec<Diffed>,
        queue: &Queue,
        main: Option<CommitSha>,
        directory: &Location,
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
        let asked = main.map_or_default(|base| {
            measured
                .iter()
                .flat_map(|each| {
                    let hunks = each.diff.hunks();
                    let path = |hunk: &grammar::git::Hunk<'_>| Location::from(hunk.path());
                    let blames = hunks.read().iter().map(|hunk| Blame {
                        range: hunk.range(),
                        base,
                        path: path(hunk),
                        directory: directory.clone(),
                    });
                    blames.map(|blame| Asked { pull: each.pull, blame }).collect::<Vec<Asked>>()
                })
                .collect()
        });
        let areas = measured.into_iter().map(|each| (each.pull, each.areas)).collect();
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
        let changed = read
            .flat_map(|(pull, heard)| {
                let blames = heard.blames();
                let shas = blames.read().iter().filter_map(|sha| sha.parse().ignoring(Ignored::Unblamed));
                shas.map(|last| Changed { pull, last }).collect::<Vec<Changed>>()
            })
            .collect();
        Traced { areas, changed }
    }
}

impl Traced {
    pub fn logs(&self, directory: &Location) -> Vec<Log> {
        let shas: BTreeSet<CommitSha> = self.changed.iter().map(|line| line.last).collect();
        shas.into_iter().map(|commit| Log { commit, directory: directory.clone() }).collect()
    }

    pub fn churned(self, logs: &[Log], logged: Vec<Result<Logged, Unanswered<Infallible>>>) -> Vec<Churned> {
        let read =
            logs.iter().zip(logged).filter_map(|(log, heard)| Some((log.commit, heard.ignoring(Ignored::Unblamed)?)));
        let cited: BTreeSet<Citing> = read
            .flat_map(|(commit, message)| {
                let trailers = SpecTrailer::each(message.as_ref());
                let details = trailers.iter().flat_map(|trailer| Cited::each(trailer.value())).map(Detail::from);
                details.map(|area| Citing { commit, area }).collect::<Vec<Citing>>()
            })
            .collect();
        let Traced { areas, changed } = self;
        let churns = |churned: &Churned| {
            changed
                .iter()
                .filter(|line| line.pull == churned.pull)
                .any(|line| cited.contains(&Citing { commit: line.last, area: churned.area.clone() }))
        };
        areas
            .into_iter()
            .flat_map(|(pull, held)| held.into_iter().map(move |area| Churned { pull, area }))
            .filter(churns)
            .collect()
    }
}
