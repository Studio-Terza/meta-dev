mod activity;
mod turns;
mod value;

use design_messages::{
    Branchings, CallSpent, Day, DayCalls, DayTools, DetailId, Headed, ProjectName, PullDetail, PullDetails, PullId,
    PullRow, Pulls, Reach, Standing, ToolSpent, Worked,
};
use gh_ports::{Listed, PullList, PullState, RecentRuns, Workflowed};
use machine::{Both, Commit, Edge, Ended, Fetch, List, Read, Refusal, Request, State};
use machine_derive::{Asking, Next};
use newtype::{Newtype, Wrapping};
use store_ports::Written;

use super::super::persistence::Persistence;
use super::super::{Ground, Kept, Local, Origin, Place, Transcripts};
use super::ingest::{Ingest, Listing, Nesting, Survey, Tally};
use crate::cli::failure::Failure;
use crate::cli::request::bars::Barred;
use crate::cli::request::ignored::Ignored;
use crate::cli::uttered::Uttered;
use invariants::Ignoring;
pub use turns::Budget;
use turns::Ledger;
use value::Worktrees;

#[derive(Debug)]
pub struct Spending(pub Option<Day>);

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
    tools: Vec<ToolSpent>,
    worktrees: Worktrees,
    runs: Vec<Workflowed>,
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
    listed: Option<PullList>,
    #[asks]
    runs: Option<RecentRuns>,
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
    ran: Vec<Workflowed>,
}

#[derive(Asking, Debug)]
pub struct Querying {
    #[asks]
    calls: Fetch<DayCalls>,
    #[asks]
    tools: Fetch<DayTools>,
    #[asks]
    branchings: Fetch<Branchings>,
    #[asks]
    pulls: Fetch<Pulls>,
    #[asks]
    details: Fetch<PullDetails>,
    budget: Budget,
    specs: Option<Place>,
    ran: Vec<Workflowed>,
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
            local: Read(ground.kept(Kept::Local).file()),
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

    fn next(self, Both(local, listed): <Self::Asks as Request>::Answer) -> Surveyed {
        let Surveying { workspace, home, budget, day, .. } = self;
        let List(own) = workspace;
        let configured = Local::heard(local);
        let origin = configured.origin(|given| home.joined(given));
        let then = Tallying { budget, day, specs: configured.specs.map(|folder| home.joined(&folder)), origin };
        match listed {
            Ok(projects) => {
                let surveys: Vec<Survey> = projects
                    .into_iter()
                    .map(|project| {
                        let reach = if project == own { Reach::Workspace } else { Reach::Foreign };
                        Survey::new(List(project), reach, Nesting::Subagents)
                    })
                    .collect();
                Surveyed::Listing(Ingest { persistence: Persistence::File, then }.take(surveys))
            }
            Err(refused) => Surveyed::Ended(Ended(Err(Failure::Refused(refused)))),
        }
    }
}

impl Edge<Result<Tally, Failure>> for Tallying {
    type Next = Tallied;

    fn take(self, tally: Result<Tally, Failure>) -> Tallied {
        let Tallying { budget, day, specs, origin } = self;
        match tally {
            Ok(_tally) => Tallied::Pulling(Pulling {
                listed: origin.clone().map(|Origin { checkout, repository }| PullList {
                    repository,
                    directory: checkout.inner().clone(),
                }),
                runs: origin.map(|Origin { checkout, repository }| RecentRuns {
                    repository,
                    directory: checkout.inner().clone(),
                }),
                budget,
                day,
                specs,
            }),
            Err(failure) => Tallied::Ended(Ended(Err(failure))),
        }
    }
}

impl State for Pulling {
    type Next = Recording;

    fn next(self, Both(listed, runs): <Self::Asks as Request>::Answer) -> Recording {
        let Pulling { budget, day, specs, .. } = self;
        let pulls = listed.and_then(|answer| answer.ignoring(Ignored::Undrained)).unwrap_or_default();
        let ran = runs.and_then(|answer| answer.ignoring(Ignored::Undrained)).unwrap_or_default();
        let rows = pulls.iter().map(Spending::row).collect();
        let details = pulls.iter().flat_map(Spending::cited).collect();
        let worked: Vec<Commit> =
            (!pulls.is_empty()).then(|| Commit::of(Worked::new(rows, details))).into_iter().collect();
        Recording { commits: worked, budget, day, specs, ran }
    }
}

impl State for Recording {
    type Next = Recorded;

    fn next(self, committed: <Self::Asks as Request>::Answer) -> Recorded {
        let Recording { budget, day, specs, ran, .. } = self;
        match committed.into_iter().collect::<Result<Vec<Written>, Refusal>>() {
            Ok(_written) => Recorded::Querying(Querying {
                calls: Fetch(DayCalls::from(day.clone())),
                tools: Fetch(DayTools::from(day)),
                branchings: Fetch(Branchings),
                pulls: Fetch(Pulls),
                details: Fetch(PullDetails),
                budget,
                specs,
                ran,
            }),
            Err(refused) => Recorded::Ended(Ended(Err(Failure::Refused(refused)))),
        }
    }
}

impl State for Querying {
    type Next = Queried;

    fn next(
        self,
        Both(calls, Both(tools, Both(branchings, Both(pulls, details)))): <Self::Asks as Request>::Answer,
    ) -> Queried {
        let Querying { budget, specs, ran, .. } = self;
        let fetched = calls.and_then(|called| {
            let worktrees = Worktrees::of(&branchings?, &pulls?, &details?);
            Ok(Spent { budget, calls: called, tools: tools?, worktrees, runs: ran })
        });
        match fetched {
            Ok(spent) => {
                let files = specs.map_or_default(|at| {
                    spent.worktrees.projects().iter().map(|file| Read(at.joined(file).file())).collect()
                });
                Queried::Valuing(Valuing { files, spent })
            }
            Err(refused) => Queried::Ended(Ended(Err(Failure::Refused(refused)))),
        }
    }
}

impl State for Valuing {
    type Next = Ended<Result<Uttered, Failure>>;

    fn next(self, read: <Self::Asks as Request>::Answer) -> Ended<Result<Uttered, Failure>> {
        let Spent { budget, calls, tools, worktrees, runs } = self.spent;
        let ledger = Ledger::of(budget, &calls, &tools, &worktrees, &Barred::specs(read), &worktrees.ran(&runs));
        let shown = ledger.shown();
        Ended(Ok(Uttered::new(shown, ledger.ended())))
    }
}

impl Spending {
    fn row(listed: &Listed) -> PullRow {
        let standing = match listed.state() {
            PullState::Open => Standing::Open,
            PullState::Merged => Standing::Merged,
            PullState::Closed => Standing::Closed,
        };
        PullRow::new(Spending::numbered(listed), Headed::new(listed.headed().as_ref().to_owned()), standing)
    }

    fn cited(listed: &Listed) -> Vec<PullDetail> {
        listed
            .cites()
            .details()
            .map(|detail| {
                let number = DetailId::new(i64::from(detail.number().inner().get()));
                PullDetail::new(Spending::numbered(listed), ProjectName::new(detail.project().to_string()), number)
            })
            .collect()
    }

    fn numbered(listed: &Listed) -> PullId {
        PullId::new(i64::from(listed.number().inner().get()))
    }
}
