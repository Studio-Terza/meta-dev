use std::fmt;

use console_ports::Shown;
use dispatch_ports::Unanswered;
use file_ports::Text;
use gh_ports::{Compare, Compared, Mergeability, Open, OpenPulls, RecentRuns, Workflowed};
use git_ports::Branch;
use invariants::Ignoring;
use json_ports::JsonFailure;
use machine::{Answerer, Driven, Ended, Next, Played, Read, Refusal, Tape, steps};
use newtype::Wrapping;
use reconcile::{Action, Attempt, Mergeable, Observed, Pull, Run, RunId};

use super::super::Ground;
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

#[derive(Debug)]
struct Planned(Vec<Action>);

impl Reconciling {
    pub fn planned<'ground, A: Answerer>(
        ground: &'ground Ground<'ground>,
        tape: Tape<A>,
    ) -> Played<Result<Uttered, Failure>> {
        Locating { local: Read(ground.kept(Kept::Local).file()), ground }.driven(tape)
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
            id: RunId::new(listed.id()),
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
    fn locating(ground: &'ground Ground<'ground>, read: Result<Text, Refusal>) -> Located {
        let local = Local::heard(read);
        let queue = local.queue.map(|file| Read(ground.resolved(&file).file()));
        match local.checkout.map(|checkout| ground.resolved(&checkout)) {
            Some(checkout) => {
                let directory = checkout.inner().clone();
                let (pulls, runs) = (OpenPulls { directory: directory.clone() }, RecentRuns { directory });
                Located::Observing(Observing { pulls, runs, queue, checkout })
            }
            None => Located::Ended(Ended(Err(Failure::Uncheckedout))),
        }
    }
}

#[steps]
impl Reconciling {
    #[asks(pulls: OpenPulls, runs: RecentRuns, queue: Option<Read>)]
    fn observing(
        checkout: &Place,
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
                Seen::Comparing(Comparing { behind, open, runs, queue })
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
        compared: Vec<Result<Compared, Unanswered<JsonFailure>>>,
    ) -> Ended<Result<Uttered, Failure>> {
        let pulls = open.iter().zip(compared).map(|(pull, behind)| Pull {
            number: pull.number(),
            branch: pull.branch().clone(),
            head: pull.head(),
            merge: Reconciling::mergeable(pull, behind),
        });
        let held = open.iter().filter_map(|pull| queue.holding(pull)).collect();
        let observed = Observed { pulls: pulls.collect(), runs, raised: Vec::new(), held, main: None, installed: None };
        let said = Shown::said(Planned(observed.reconciled()));
        Ended(Ok(Uttered::new(said, Ok(Outcome::Reconciled))))
    }
}

impl fmt::Display for Planned {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|action| match action {
            Action::Dispatch { pull, branch } => writeln!(formatter, "dispatch mutants for #{pull} on {branch}"),
            Action::Cancel(run) => writeln!(formatter, "cancel run {}", run.into_inner()),
            Action::Update(pull) => writeln!(formatter, "update #{pull} from main"),
            Action::Merge { pull, head } => writeln!(formatter, "merge #{pull} at {head}"),
            Action::Escalate(raised) => writeln!(formatter, "escalate #{}: {:?}", raised.pull, raised.cause),
            Action::Install(head) => writeln!(formatter, "install {head}"),
        })
    }
}
