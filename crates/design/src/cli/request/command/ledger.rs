mod activity;
mod turns;
mod value;

use cites::PullDetails;
use design_messages::{Day, Reach};
use file_ports::Root;
use gh_ports::{PullList, RecentRuns};
use machine::{Commit, Edge, Ended, Fetch, List, Read, Refusal, State};
use machine_derive::{Asking, Next};
use store_ports::Written;

use super::super::persistence::Persistence;
use super::super::{Ground, Local, Locals, Origin, Spec, Transcripts};
use super::ingest::{Ingest, Listing, Nesting, Survey, Tally};
use crate::cli::failure::Failure;
use crate::cli::request::bars::Barred;
use crate::cli::request::ignored::Ignored;
use crate::cli::uttered::Uttered;
use activity::{DayTools, Tooled};
use invariants::Ignoring;
pub use turns::{Budget, Ledger};
use turns::{CallSpent, DayCalls};
use value::{Gated, Pulled, Pulls, Sightings, Worked, Worktrees};

#[derive(Debug)]
pub struct Spending(Option<Day>);

impl Spending {
    #[must_use]
    pub fn new(day: Option<Day>) -> Spending {
        Spending(day)
    }
}

#[derive(Debug)]
pub struct Tallying<'ground> {
    ground: &'ground Ground,
    day: Option<Day>,
    local: Local,
}

#[derive(Debug)]
pub struct Spent {
    calls: Vec<CallSpent>,
    tools: Tooled,
    worktrees: Worktrees,
    runs: Vec<Gated>,
}

#[derive(Next, Debug)]
pub enum Surveyed<'ground> {
    Listing(Listing<Tallying<'ground>>),
    Ended(Ended<Result<Uttered, Failure>>),
}

#[derive(Next, Debug)]
pub enum Tallied<'ground> {
    Pulling(Pulling<'ground>),
    Ended(Ended<Result<Uttered, Failure>>),
}

#[derive(Next, Debug)]
pub enum Recorded<'ground> {
    Querying(Querying<'ground>),
    Ended(Ended<Result<Uttered, Failure>>),
}

#[derive(Next, Debug)]
pub enum Queried<'ground> {
    Valuing(Valuing<'ground>),
    Ended(Ended<Result<Uttered, Failure>>),
}

#[derive(Asking, Debug)]
pub struct Surveying<'ground> {
    #[asks]
    local: Locals,
    #[asks]
    projects: List,
    workspace: List,
    ground: &'ground Ground,
    day: Option<Day>,
}

#[derive(Asking, Debug)]
pub struct Pulling<'ground> {
    #[asks]
    listed: Option<PullList<Pulled>>,
    #[asks]
    runs: Option<RecentRuns<Gated>>,
    ground: &'ground Ground,
    day: Option<Day>,
    local: Local,
}

#[derive(Asking, Debug)]
pub struct Recording<'ground> {
    #[asks]
    commits: Vec<Commit>,
    ground: &'ground Ground,
    day: Option<Day>,
    local: Local,
    ran: Vec<Gated>,
}

#[derive(Asking, Debug)]
pub struct Querying<'ground> {
    #[asks]
    calls: Fetch<DayCalls>,
    #[asks]
    tools: Fetch<DayTools>,
    #[asks]
    sightings: Fetch<Sightings>,
    #[asks]
    pulls: Fetch<Pulls>,
    #[asks]
    details: Fetch<PullDetails>,
    ground: &'ground Ground,
    local: Local,
    ran: Vec<Gated>,
}

#[derive(Asking, Debug)]
pub struct Valuing<'ground> {
    #[asks]
    files: Vec<Read>,
    ground: &'ground Ground,
    spent: Spent,
}

impl<'ground> Edge<&'ground Ground> for Spending {
    type Next = Surveying<'ground>;

    fn take(self, ground: &'ground Ground) -> Surveying<'ground> {
        Surveying {
            local: ground.locals(),
            projects: ground.listing(Transcripts::Every),
            workspace: ground.listing(Transcripts::Workspace),
            ground,
            day: self.0,
        }
    }
}

impl<'ground> State for Surveying<'ground> {
    type Next = Surveyed<'ground>;

    fn next(self, SurveyingAsks { local, projects: listed }: Self::Answer) -> Surveyed<'ground> {
        let Surveying { workspace, ground, day, .. } = self;
        let then = Tallying { ground, day, local };
        match listed {
            Ok(projects) => {
                let surveys: Vec<Survey> = projects
                    .into_iter()
                    .map(|project| {
                        let list = List::new(Root::from(project));
                        let reach = if list == workspace { Reach::Workspace } else { Reach::Foreign };
                        Survey::new(list, reach, Nesting::Subagents)
                    })
                    .collect();
                Surveyed::Listing(Ingest::new(Persistence::File, then).take(surveys))
            }
            Err(refused) => Surveyed::Ended(Ended::new(Err(Failure::Refused(refused)))),
        }
    }
}

impl<'ground> Edge<Result<Tally, Failure>> for Tallying<'ground> {
    type Next = Tallied<'ground>;

    fn take(self, tally: Result<Tally, Failure>) -> Tallied<'ground> {
        let Tallying { ground, day, local } = self;
        let origin = local.origin();
        match tally {
            Ok(_tally) => Tallied::Pulling(Pulling {
                listed: origin.as_ref().map(Origin::listed),
                runs: origin.as_ref().map(Origin::recent),
                ground,
                day,
                local,
            }),
            Err(failure) => Tallied::Ended(Ended::new(Err(failure))),
        }
    }
}

impl<'ground> State for Pulling<'ground> {
    type Next = Recording<'ground>;

    fn next(self, PullingAsks { listed, runs }: Self::Answer) -> Recording<'ground> {
        let Pulling { ground, day, local, .. } = self;
        let pulls = listed.and_then(|answer| answer.ignoring(Ignored::Undrained)).unwrap_or_default();
        let ran = runs.and_then(|answer| answer.ignoring(Ignored::Undrained)).unwrap_or_default();
        let worked: Vec<Commit> = (!pulls.is_empty()).then(|| Commit::of(Worked::from(pulls))).into_iter().collect();
        Recording { commits: worked, ground, day, local, ran }
    }
}

impl<'ground> State for Recording<'ground> {
    type Next = Recorded<'ground>;

    fn next(self, committed: Self::Answer) -> Recorded<'ground> {
        let Recording { ground, day, local, ran, .. } = self;
        match committed.into_iter().collect::<Result<Vec<Written>, Refusal>>() {
            Ok(_written) => Recorded::Querying(Querying {
                calls: Fetch::new(DayCalls::from(day.clone())),
                tools: Fetch::new(DayTools::from(day)),
                sightings: Fetch::new(Sightings),
                pulls: Fetch::new(Pulls),
                details: Fetch::new(PullDetails),
                ground,
                local,
                ran,
            }),
            Err(refused) => Recorded::Ended(Ended::new(Err(Failure::Refused(refused)))),
        }
    }
}

impl<'ground> State for Querying<'ground> {
    type Next = Queried<'ground>;

    fn next(self, QueryingAsks { calls, tools, sightings, pulls, details }: Self::Answer) -> Queried<'ground> {
        let Querying { ground, local, ran, .. } = self;
        let fetched = calls.and_then(|called| {
            let worktrees = Worktrees::of(sightings?, pulls?, &details?);
            Ok(Spent { calls: called, tools: tools?, worktrees, runs: ran })
        });
        match fetched {
            Ok(spent) => Queried::Valuing(Valuing { files: local.reads(&spent.worktrees.projects()), ground, spent }),
            Err(refused) => Queried::Ended(Ended::new(Err(Failure::Refused(refused)))),
        }
    }
}

impl State for Valuing<'_> {
    type Next = Ended<Result<Uttered, Failure>>;

    fn next(self, read: Self::Answer) -> Ended<Result<Uttered, Failure>> {
        Ended::new(Ok(self.ground.ledger(&self.spent, &Barred::specs(read)).uttered()))
    }
}

impl Spent {
    pub fn billed(&self, budget: Budget, specs: &[Spec]) -> Ledger {
        let Spent { calls, tools, worktrees, runs } = self;
        Ledger::of(budget, calls, tools, worktrees, specs, &worktrees.ran(runs))
    }
}
