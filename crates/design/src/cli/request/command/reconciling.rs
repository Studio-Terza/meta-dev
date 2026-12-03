use std::fmt;

use console_ports::Shown;
use dispatch_ports::{Ran, Unanswered};
use file_ports::Text;
use gh_ports::{
    BranchUpdate, Compare, Compared, Mergeability, MutantsDispatch, Open, OpenPulls, PullMerge, RecentRuns, RunCancel,
    Workflowed,
};
use git_ports::Branch;
use invariants::Ignoring;
use json_ports::JsonFailure;
use machine::{Answerer, Driven, Ended, Next, Played, Read, Refusal, Tape, steps};
use newtype::Wrapping;
use reconcile::{Action, Attempt, Mergeable, Observed, Pull, Run};

use super::super::Ground;
use super::super::persistence::Persistence;
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Kept, Local, Place, Queue};
use crate::cli::uttered::Uttered;

#[derive(Debug)]
pub struct Reconciling;

#[derive(Next, Debug)]
enum Located {
    Ended(Ended<Result<Uttered, Failure>>),
    Observing(Observing),
}

#[derive(Next, Debug)]
enum Seen {
    Ended(Ended<Result<Uttered, Failure>>),
    Comparing(Comparing),
}

#[derive(Next, Debug)]
enum Judged {
    Ended(Ended<Result<Uttered, Failure>>),
    Emitting(Emitting),
}

#[derive(Debug)]
struct Planned(Vec<Action>);

impl Reconciling {
    pub fn planned<'ground, A: Answerer>(
        ground: &'ground Ground<'ground>,
        persistence: Persistence,
        tape: Tape<A>,
    ) -> Played<Result<Uttered, Failure>> {
        Locating { local: Read(ground.kept(Kept::Local).file()), ground, persistence }.driven(tape)
    }

    fn mergeable(open: &Open, compared: Result<Compared, Unanswered<JsonFailure>>) -> Mergeable {
        let behind = compared.ignoring(Ignored::Uncompared).and_then(Compared::behind);
        match (open.mergeable(), behind) {
            (Mergeability::Conflicting, _behind) => Mergeable::Conflicting,
            (Mergeability::Clean | Mergeability::Unknown, Some(_lacking)) => Mergeable::Behind,
            (Mergeability::Clean | Mergeability::Unknown, None) => Mergeable::Clean,
        }
    }

    fn run(listed: &Workflowed) -> Option<Run> {
        let branch = Branch::try_from(listed.branch().as_ref().to_owned()).ignoring(Ignored::Unbranched)?;
        Some(Run {
            id: listed.id(),
            branch,
            head: listed.head(),
            workflow: listed.workflow(),
            attempt: Attempt::new(listed.attempt()),
            status: listed.status(),
        })
    }
}

#[steps]
impl<'ground> Reconciling {
    #[asks(local: Read)]
    fn locating(ground: &'ground Ground<'ground>, persistence: Persistence, read: Result<Text, Refusal>) -> Located {
        let local = Local::heard(read);
        let queue = local.queue.map(|file| Read(ground.resolved(&file).file()));
        match local.checkout.map(|checkout| ground.resolved(&checkout)) {
            Some(checkout) => {
                let directory = checkout.inner().clone();
                let (pulls, runs) = (OpenPulls { directory: directory.clone() }, RecentRuns { directory });
                Located::Observing(Observing { pulls, runs, queue, checkout, persistence })
            }
            None => Located::Ended(Ended(Err(Failure::Uncheckedout))),
        }
    }
}

#[steps]
impl Reconciling {
    #[asks(pulls: OpenPulls, runs: RecentRuns, queue: Option<Read>)]
    fn observing(
        checkout: Place,
        persistence: Persistence,
        opened: Result<Vec<Open>, Unanswered<JsonFailure>>,
        ran: Result<Vec<Workflowed>, Unanswered<JsonFailure>>,
        queued: Option<Result<Text, Refusal>>,
    ) -> Seen {
        let read = queued.map_or(Ok(Queue::default()), Queue::heard);
        match (opened, ran, read) {
            (Ok(open), Ok(listed), Ok(queue)) => {
                let behind = open
                    .iter()
                    .map(|pull| Compare::Behind { head: pull.head(), directory: checkout.inner().clone() })
                    .collect();
                let runs = listed.iter().filter_map(Reconciling::run).collect();
                Seen::Comparing(Comparing { behind, open, runs, queue, checkout, persistence })
            }
            (Err(_), _, _) | (_, Err(_), _) => Seen::Ended(Ended(Err(Failure::Unobserved))),
            (Ok(_), Ok(_), Err(failure)) => Seen::Ended(Ended(Err(failure))),
        }
    }

    #[asks(behind: Vec<Compare>)]
    fn comparing(
        open: &[Open],
        runs: Vec<Run>,
        queue: &Queue,
        checkout: &Place,
        persistence: Persistence,
        compared: Vec<Result<Compared, Unanswered<JsonFailure>>>,
    ) -> Judged {
        let pulls = open.iter().zip(compared).map(|(pull, behind)| Pull {
            number: pull.number(),
            branch: pull.branch().clone(),
            head: pull.head(),
            merge: Reconciling::mergeable(pull, behind),
        });
        let held = open.iter().filter_map(|pull| queue.holding(pull)).collect();
        let observed = Observed { pulls: pulls.collect(), runs, raised: Vec::new(), held, main: None, installed: None };
        let planned = Planned(observed.reconciled());
        match persistence {
            Persistence::DryRun => {
                Judged::Ended(Ended(Ok(Uttered::new(Shown::said(planned), Ok(Outcome::Reconciled)))))
            }
            Persistence::File => Judged::Emitting(planned.emitting(checkout)),
        }
    }

    #[asks(dispatches: Vec<MutantsDispatch>, cancels: Vec<RunCancel>, updates: Vec<BranchUpdate>, merges: Vec<PullMerge>)]
    fn emitting(
        planned: Planned,
        dispatched: Vec<Option<Ran>>,
        cancelled: Vec<Option<Ran>>,
        updated: Vec<Option<Ran>>,
        merged: Vec<Option<Ran>>,
    ) -> Ended<Result<Uttered, Failure>> {
        let failed = [dispatched, cancelled, updated, merged]
            .into_iter()
            .flatten()
            .any(|answer| answer.as_ref().and_then(Ran::succeeded).is_none());
        let ended = if failed { Err(Failure::Unemitted) } else { Ok(Outcome::Reconciled) };
        Ended(Ok(Uttered::new(Shown::said(planned), ended)))
    }
}

impl Planned {
    fn emitting(self, checkout: &Place) -> Emitting {
        let directory = checkout.inner();
        let mut emitting = Emitting {
            dispatches: Vec::new(),
            cancels: Vec::new(),
            updates: Vec::new(),
            merges: Vec::new(),
            planned: Planned(Vec::new()),
        };
        self.0.iter().for_each(|action| match action {
            Action::Dispatch { pull, branch } => emitting.dispatches.push(MutantsDispatch {
                branch: branch.clone(),
                pull: *pull,
                directory: directory.clone(),
            }),
            Action::Cancel(run) => emitting.cancels.push(RunCancel { run: *run, directory: directory.clone() }),
            Action::Update(pull) => emitting.updates.push(BranchUpdate { pull: *pull, directory: directory.clone() }),
            Action::Merge { pull, head } => {
                emitting.merges.push(PullMerge { pull: *pull, head: *head, directory: directory.clone() });
            }
            Action::Escalate(_) | Action::Install(_) => {}
        });
        Emitting { planned: self, ..emitting }
    }
}

impl fmt::Display for Planned {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|action| match action {
            Action::Dispatch { pull, branch } => writeln!(formatter, "dispatch mutants for #{pull} on {branch}"),
            Action::Cancel(run) => writeln!(formatter, "cancel run {run}"),
            Action::Update(pull) => writeln!(formatter, "update #{pull} from main"),
            Action::Merge { pull, head } => writeln!(formatter, "merge #{pull} at {head}"),
            Action::Escalate(raised) => writeln!(formatter, "escalate #{}: {:?}", raised.pull, raised.cause),
            Action::Install(head) => writeln!(formatter, "install {head}"),
        })
    }
}
