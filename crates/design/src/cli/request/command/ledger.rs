mod activity;
mod turns;
mod value;

use design_messages::{
    Branching, Branchings, CallSpent, Day, DayCalls, DayTools, DetailId, Headed, ProjectName, PullDetail, PullDetails,
    PullId, PullRow, Pulls, Reach, Standing, ToolSpent, Worked,
};
use dispatch_ports::Unanswered;
use file_ports::Text;
use gh_ports::{Listed, PullList, PullState, RecentRuns, Workflowed};
use grammar::Grammar;
use grammar::spec_line::SpecLine;
use json_ports::JsonFailure;
use machine::{Commit, Edge, Ended, Fetch, File, List, Next, Read, Refusal, State};
use newtype::Wrapping;
use store_ports::Written;

use super::super::persistence::Persistence;
use super::super::{Ground, Kept, Local, Origin, Place, Transcripts};
use super::ingest::{Ingest, Listing, Nesting, Survey, Tally};
use crate::cli::failure::Failure;
use crate::cli::request::bars::{Barred, Unbarred};
use crate::cli::request::cited::Detail;
use crate::cli::uttered::Uttered;
use turns::Ledger;
use value::Worktrees;

#[derive(Debug, Edge)]
#[edge(on = Result<Tally, Failure>, to = Tallied, by = Spending::tallied)]
pub struct Spending {
    day: Option<Day>,
    specs: Option<Place>,
    origin: Option<Origin>,
}

#[derive(Debug)]
pub struct Spent {
    calls: Vec<CallSpent>,
    tools: Vec<ToolSpent>,
    worktrees: Worktrees,
    runs: Vec<Workflowed>,
}

#[derive(Debug)]
struct Gathered {
    calls: Vec<CallSpent>,
    tools: Vec<ToolSpent>,
    branchings: Vec<Branching>,
    pulls: Vec<PullRow>,
    details: Vec<PullDetail>,
}

#[derive(Next, Debug)]
pub enum Surveyed {
    Listing(Listing<Spending>),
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

#[derive(State, Debug)]
#[state(Next = Surveyed, by = Spending::surveying)]
pub struct Surveying {
    #[asks]
    local: Read,
    #[asks]
    projects: List,
    workspace: List,
    home: Place,
    day: Option<Day>,
}

#[derive(State, Debug)]
#[state(Next = Recording, by = Spending::pulling)]
pub struct Pulling {
    #[asks]
    listed: Option<PullList>,
    #[asks]
    runs: Option<RecentRuns>,
    day: Option<Day>,
    specs: Option<Place>,
}

#[derive(State, Debug)]
#[state(Next = Recorded, by = Spending::recording)]
pub struct Recording {
    #[asks]
    commits: Vec<Commit>,
    day: Option<Day>,
    specs: Option<Place>,
    ran: Vec<Workflowed>,
}

#[derive(State, Debug)]
#[state(Next = Queried, by = Spending::querying)]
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
    specs: Option<Place>,
    ran: Vec<Workflowed>,
}

#[derive(State, Debug)]
#[state(Next = Ended<Result<Uttered, Failure>>, by = Spending::valuing)]
pub struct Valuing {
    #[asks]
    files: Vec<Read>,
    spent: Spent,
}

impl Spending {
    pub fn begun(ground: &Ground, day: Option<Day>) -> Surveying {
        Surveying {
            local: Read(ground.kept(Kept::Local).file()),
            projects: ground.listing(Transcripts::Every),
            workspace: ground.listing(Transcripts::Workspace),
            home: ground.resolved(&super::super::Given::default()),
            day,
        }
    }

    pub fn surveying(state: Surveying, local: Result<Text, Refusal>, listed: Result<Vec<File>, Refusal>) -> Surveyed {
        let Surveying { workspace, home, day, .. } = state;
        let List(own) = workspace;
        let configured = match Local::heard(local) {
            Ok(configured) => configured,
            Err(failure) => return Surveyed::Ended(Ended(Err(failure))),
        };
        let origin = configured.origin(|given| home.joined(given));
        let spending = Spending { day, specs: configured.specs.map(|folder| home.joined(&folder)), origin };
        match listed {
            Ok(projects) => {
                let surveys = projects
                    .into_iter()
                    .map(|project| {
                        let reach = if project == own { Reach::Workspace } else { Reach::Foreign };
                        Survey::new(List(project), reach, Nesting::Subagents)
                    })
                    .collect();
                Surveyed::Listing(Ingest::over(surveys, Persistence::File, spending))
            }
            Err(refused) => Surveyed::Ended(Ended(Err(Failure::Refused(refused)))),
        }
    }

    fn tallied(self, tally: Result<Tally, Failure>) -> Tallied {
        let Spending { day, specs, origin } = self;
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
                day,
                specs,
            }),
            Err(failure) => Tallied::Ended(Ended(Err(failure))),
        }
    }

    pub fn pulling(
        state: Pulling,
        listed: Option<Result<Vec<Listed>, Unanswered<JsonFailure>>>,
        runs: Option<Result<Vec<Workflowed>, Unanswered<JsonFailure>>>,
    ) -> Recording {
        let Pulling { day, specs, .. } = state;
        let pulls = listed.into_iter().flatten().flatten().collect::<Vec<Listed>>();
        let ran = runs.into_iter().flatten().flatten().collect::<Vec<Workflowed>>();
        let rows = pulls.iter().map(Spending::row).collect();
        let details = pulls.iter().flat_map(Spending::cited).collect();
        let worked: Vec<Commit> =
            (!pulls.is_empty()).then(|| Commit::of(Worked::new(rows, details))).into_iter().collect();
        Recording { commits: worked, day, specs, ran }
    }

    pub fn recording(state: Recording, committed: Vec<Result<Written, Refusal>>) -> Recorded {
        let Recording { day, specs, ran, .. } = state;
        match committed.into_iter().collect::<Result<Vec<Written>, Refusal>>() {
            Ok(_written) => Recorded::Querying(Querying {
                calls: Fetch(DayCalls::from(day.clone())),
                tools: Fetch(DayTools::from(day)),
                branchings: Fetch(Branchings),
                pulls: Fetch(Pulls),
                details: Fetch(PullDetails),
                specs,
                ran,
            }),
            Err(refused) => Recorded::Ended(Ended(Err(Failure::Refused(refused)))),
        }
    }

    pub fn querying(
        state: Querying,
        calls: Result<Vec<CallSpent>, Refusal>,
        tools: Result<Vec<ToolSpent>, Refusal>,
        branchings: Result<Vec<Branching>, Refusal>,
        pulls: Result<Vec<PullRow>, Refusal>,
        details: Result<Vec<PullDetail>, Refusal>,
    ) -> Queried {
        let Querying { specs, ran, .. } = state;
        let fetched = calls.and_then(|called| {
            Ok(Gathered { calls: called, tools: tools?, branchings: branchings?, pulls: pulls?, details: details? })
        });
        let read = match fetched {
            Ok(Gathered { calls: called, tools: used, branchings: made, pulls: opened, details: cited }) => {
                let worked = Worktrees::of(&made, &opened, &cited);
                worked.map(|worktrees| Spent { calls: called, tools: used, worktrees, runs: ran })
            }
            Err(refused) => Err(Failure::Refused(refused)),
        };
        match read {
            Ok(spent) => {
                let files = specs.map_or_default(|at| {
                    spent.worktrees.projects().iter().map(|file| Read(at.joined(file).file())).collect()
                });
                Queried::Valuing(Valuing { files, spent })
            }
            Err(failure) => Queried::Ended(Ended(Err(failure))),
        }
    }

    pub fn valuing(state: Valuing, read: Vec<Result<Text, Refusal>>) -> Ended<Result<Uttered, Failure>> {
        let Valuing { files, spent } = state;
        let Spent { calls, tools, worktrees, runs } = spent;
        let specs = match Barred::specs(&files, read) {
            Ok(specs) => Ok(specs),
            Err(Unbarred::Unread(spec) | Unbarred::Untyped(spec)) => {
                Err(Failure::Unbarred { spec: spec.inner().clone() })
            }
        };
        match specs.and_then(|typed| worktrees.ran(&runs).map(|ran| (typed, ran))) {
            Ok((typed, ran)) => {
                let ledger = Ledger::of(&calls, &tools, &worktrees, &typed, &ran);
                let shown = ledger.shown();
                Ended(Ok(Uttered::new(shown, ledger.ended())))
            }
            Err(failure) => Ended(Err(failure)),
        }
    }

    fn row(listed: &Listed) -> PullRow {
        let standing = match listed.state() {
            PullState::Open => Standing::Open,
            PullState::Merged => Standing::Merged,
            PullState::Closed => Standing::Closed,
        };
        PullRow::new(Spending::numbered(listed), Headed::new(listed.headed().as_ref().to_owned()), standing)
    }

    fn cited(listed: &Listed) -> Vec<PullDetail> {
        let summary = listed.summary();
        let line = summary.as_deref().and_then(SpecLine::read);
        let details: Vec<Detail> = line.map_or_default(|read| read.cited().iter().copied().map(Detail::from).collect());
        details
            .iter()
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
