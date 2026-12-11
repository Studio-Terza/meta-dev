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
use crate::cli::request::bars::Barred;
use crate::cli::request::cited::Detail;
use crate::cli::request::ignored::Ignored;
use crate::cli::uttered::Uttered;
use invariants::Ignoring;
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
        let configured = Local::heard(local);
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
        let pulls = listed.and_then(|answer| answer.ignoring(Ignored::Undrained)).unwrap_or_default();
        let ran = runs.and_then(|answer| answer.ignoring(Ignored::Undrained)).unwrap_or_default();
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
            let worktrees = Worktrees::of(&branchings?, &pulls?, &details?);
            Ok(Spent { calls: called, tools: tools?, worktrees, runs: ran })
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

    pub fn valuing(state: Valuing, read: Vec<Result<Text, Refusal>>) -> Ended<Result<Uttered, Failure>> {
        let Spent { calls, tools, worktrees, runs } = state.spent;
        let ledger = Ledger::of(&calls, &tools, &worktrees, &Barred::specs(read), &worktrees.ran(&runs));
        let shown = ledger.shown();
        Ended(Ok(ledger.made(|ended| Uttered::new(shown, ended))))
    }

    fn row(listed: &Listed) -> PullRow {
        listed.made(|_number, state, headed| {
            let standing = match state {
                PullState::Open => Standing::Open,
                PullState::Merged => Standing::Merged,
                PullState::Closed => Standing::Closed,
            };
            PullRow::new(Spending::numbered(listed), Headed::new(headed.as_ref().to_owned()), standing)
        })
    }

    fn cited(listed: &Listed) -> Vec<PullDetail> {
        let summary = listed.summary();
        let line = summary.as_deref().and_then(SpecLine::read);
        let details: Vec<Detail> =
            line.map_or_default(|read| read.cited().iter().copied().map(|cited| cited.made()).collect());
        details
            .iter()
            .map(|detail| {
                detail.made(|project, held| {
                    let number = DetailId::new(i64::from(held.inner().get()));
                    PullDetail::new(Spending::numbered(listed), ProjectName::new(project.to_string()), number)
                })
            })
            .collect()
    }

    fn numbered(listed: &Listed) -> PullId {
        listed.made(|number, _state, _headed| PullId::new(i64::from(number.inner().get())))
    }
}
