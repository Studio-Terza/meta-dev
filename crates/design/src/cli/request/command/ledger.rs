mod activity;
mod turns;
mod value;

use cites::PullDetails;
use design_messages::{Day, Reach};
use gh_ports::{PullList, RecentRuns};
use machine::{Commit, Edge, Ended, Fetch, List, Read, Refusal, State};
use machine_derive::{Asking, Next};
use store_ports::Written;

use super::super::persistence::Persistence;
use super::super::{Ground, Kept, Local, Origin, Place, Transcripts};
use super::ingest::{Ingest, Listing, Nesting, Survey, Tally};
use crate::cli::failure::Failure;
use crate::cli::request::bars::Barred;
use crate::cli::request::ignored::Ignored;
use crate::cli::uttered::Uttered;
use activity::{DayTools, Tooled};
use invariants::Ignoring;
pub use turns::Budget;
use turns::{CallSpent, DayCalls, Ledger};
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
pub struct Tallying {
    budget: Budget,
    day: Option<Day>,
    specs: Option<Place>,
    origin: Option<Origin>,
}

#[derive(Debug)]
pub struct Spent {
    budget: Budget,
    calls: Vec<CallSpent>,
    tools: Tooled,
    worktrees: Worktrees,
    runs: Vec<Gated>,
}

#[derive(Next, Debug)]
pub enum Surveyed {
    Listing(Listing<Tallying>),
    Ended(Ended<Result<Uttered, Failure>>),
}

#[derive(Next, Debug)]
pub enum Tallied {
    Pulling(Pulling),
    Ended(Ended<Result<Uttered, Failure>>),
}

#[derive(Next, Debug)]
pub enum Recorded {
    Querying(Querying),
    Ended(Ended<Result<Uttered, Failure>>),
}

#[derive(Next, Debug)]
pub enum Queried {
    Valuing(Valuing),
    Ended(Ended<Result<Uttered, Failure>>),
}

#[derive(Asking, Debug)]
pub struct Surveying {
    #[asks]
    local: Read,
    #[asks]
    projects: List,
    workspace: List,
    home: Place,
    budget: Budget,
    day: Option<Day>,
}

#[derive(Asking, Debug)]
pub struct Pulling {
    #[asks]
    listed: Option<PullList<Pulled>>,
    #[asks]
    runs: Option<RecentRuns<Gated>>,
    budget: Budget,
    day: Option<Day>,
    specs: Option<Place>,
}

#[derive(Asking, Debug)]
pub struct Recording {
    #[asks]
    commits: Vec<Commit>,
    budget: Budget,
    day: Option<Day>,
    specs: Option<Place>,
    ran: Vec<Gated>,
}

#[derive(Asking, Debug)]
pub struct Querying {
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
    budget: Budget,
    specs: Option<Place>,
    ran: Vec<Gated>,
}

#[derive(Asking, Debug)]
pub struct Valuing {
    #[asks]
    files: Vec<Read>,
    spent: Spent,
}

impl Edge<&Ground> for Spending {
    type Next = Surveying;

    fn take(self, ground: &Ground) -> Surveying {
        Surveying {
            local: Read::new(ground.kept(Kept::Local).file()),
            projects: ground.listing(Transcripts::Every),
            workspace: ground.listing(Transcripts::Workspace),
            home: ground.resolved(&super::super::Given::default()),
            budget: ground.config().ledger(),
            day: self.0,
        }
    }
}

impl State for Surveying {
    type Next = Surveyed;

    fn next(self, SurveyingAsks { local, projects: listed }: Self::Answer) -> Surveyed {
        let Surveying { workspace, home, budget, day, .. } = self;
        let configured = Local::heard(local);
        let then = Tallying { budget, day, specs: configured.specs(&home), origin: configured.origin(&home) };
        match listed {
            Ok(projects) => {
                let surveys: Vec<Survey> = projects
                    .into_iter()
                    .map(|project| {
                        let list = List::new(project);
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

impl Edge<Result<Tally, Failure>> for Tallying {
    type Next = Tallied;

    fn take(self, tally: Result<Tally, Failure>) -> Tallied {
        let Tallying { budget, day, specs, origin } = self;
        match tally {
            Ok(_tally) => Tallied::Pulling(Pulling {
                listed: origin.as_ref().map(Origin::listed),
                runs: origin.as_ref().map(Origin::recent),
                budget,
                day,
                specs,
            }),
            Err(failure) => Tallied::Ended(Ended::new(Err(failure))),
        }
    }
}

impl State for Pulling {
    type Next = Recording;

    fn next(self, PullingAsks { listed, runs }: Self::Answer) -> Recording {
        let Pulling { budget, day, specs, .. } = self;
        let pulls = listed.and_then(|answer| answer.ignoring(Ignored::Undrained)).unwrap_or_default();
        let ran = runs.and_then(|answer| answer.ignoring(Ignored::Undrained)).unwrap_or_default();
        let worked: Vec<Commit> = (!pulls.is_empty()).then(|| Commit::of(Worked::from(pulls))).into_iter().collect();
        Recording { commits: worked, budget, day, specs, ran }
    }
}

impl State for Recording {
    type Next = Recorded;

    fn next(self, committed: Self::Answer) -> Recorded {
        let Recording { budget, day, specs, ran, .. } = self;
        match committed.into_iter().collect::<Result<Vec<Written>, Refusal>>() {
            Ok(_written) => Recorded::Querying(Querying {
                calls: Fetch::new(DayCalls::from(day.clone())),
                tools: Fetch::new(DayTools::from(day)),
                sightings: Fetch::new(Sightings),
                pulls: Fetch::new(Pulls),
                details: Fetch::new(PullDetails),
                budget,
                specs,
                ran,
            }),
            Err(refused) => Recorded::Ended(Ended::new(Err(Failure::Refused(refused)))),
        }
    }
}

impl State for Querying {
    type Next = Queried;

    fn next(self, QueryingAsks { calls, tools, sightings, pulls, details }: Self::Answer) -> Queried {
        let Querying { budget, specs, ran, .. } = self;
        let fetched = calls.and_then(|called| {
            let worktrees = Worktrees::of(sightings?, pulls?, &details?);
            Ok(Spent { budget, calls: called, tools: tools?, worktrees, runs: ran })
        });
        match fetched {
            Ok(spent) => {
                let files = specs.map_or_default(|at| {
                    spent.worktrees.projects().iter().map(|file| Read::new(at.joined(file).file())).collect()
                });
                Queried::Valuing(Valuing { files, spent })
            }
            Err(refused) => Queried::Ended(Ended::new(Err(Failure::Refused(refused)))),
        }
    }
}

impl State for Valuing {
    type Next = Ended<Result<Uttered, Failure>>;

    fn next(self, read: Self::Answer) -> Ended<Result<Uttered, Failure>> {
        let Spent { budget, calls, tools, worktrees, runs } = self.spent;
        let ledger = Ledger::of(budget, &calls, &tools, &worktrees, &Barred::specs(read), &worktrees.ran(&runs));
        Ended::new(Ok(ledger.uttered()))
    }
}
