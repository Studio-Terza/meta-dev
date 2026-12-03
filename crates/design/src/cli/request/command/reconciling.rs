use std::fmt;

use console_ports::Shown;
use dispatch_ports::{Ran, Unanswered};
use file_ports::Text;
use gh_ports::{
    BranchUpdate, Compare, Compared, Mergeability, MutantsDispatch, Open, OpenPulls, PullMerge, PullNumber, RecentRuns,
    RunCancel, Workflowed,
};
use git_ports::Branch;
use invariants::Ignoring;
use json_ports::JsonFailure;
use machine::{Answerer, Boxed, Driven, Edge, Ended, Next, Played, Read, Refusal, Tape, steps};
use newtype::Wrapping;
use reconcile::{Action, Attempt, Kind, Mergeable, Observed, Pull, Run};

use super::super::Ground;
use super::super::persistence::Persistence;
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Kept, Local, Place, Queue};
use crate::cli::uttered::Uttered;

#[derive(Debug)]
pub struct Reconciling;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Merges {
    Taken,
    Withheld,
}

#[derive(Debug)]
pub struct Reconciles<K> {
    checkout: Place,
    queue: Queue,
    persistence: Persistence,
    merges: Merges,
    then: K,
}

#[derive(Debug)]
pub struct Reconciled(Vec<Emitted>);

#[derive(Clone, Debug)]
pub struct Emitted {
    action: Action,
    carried: Carried,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Followed {
    Updated(PullNumber),
    Behind(PullNumber),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Carried {
    Planned,
    Done,
    Refused,
    Withheld,
}

#[derive(Edge, Debug)]
#[edge(on = Result<Reconciled, Failure>, to = Ended<Result<Uttered, Failure>>, by = Telling::told)]
struct Telling(Persistence);

#[derive(Next, Debug)]
enum Located {
    Ended(Ended<Result<Uttered, Failure>>),
    Queueing(Queueing),
    Observing(Observing<Telling>),
}

#[derive(Next, Debug)]
enum Queued {
    Ended(Ended<Result<Uttered, Failure>>),
    Observing(Observing<Telling>),
}

#[derive(Next, Debug)]
pub enum Seen<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    Done(K::Next),
    Comparing(Boxed<Comparing<K>>),
}

#[derive(Next, Debug)]
pub enum Judged<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    Done(K::Next),
    Moving(Moving<K>),
    Dispatching(Dispatching<K>),
}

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

impl<K: Edge<Result<Reconciled, Failure>>> Reconciles<K>
where
    K::Next: Driven,
{
    pub fn begun(checkout: Place, queue: Queue, persistence: Persistence, merges: Merges, then: K) -> Observing<K> {
        let pulls = OpenPulls { directory: checkout.inner().clone() };
        Observing { pulls, reconciles: Reconciles { checkout, queue, persistence, merges, then } }
    }

    fn ended(self, reconciled: Result<Reconciled, Failure>) -> K::Next {
        self.then.take(reconciled)
    }

    fn advanced(self, carried: Vec<Emitted>) -> Judged<K> {
        let refused: Vec<Action> = carried
            .iter()
            .filter(|emitted| emitted.carried == Carried::Refused)
            .map(|emitted| emitted.action.clone())
            .collect();
        let planned: Vec<Emitted> = carried
            .into_iter()
            .map(|emitted| match emitted.action {
                Action::Dispatch { pull, .. } if refused.contains(&Action::Update(pull)) => {
                    Emitted { carried: Carried::Withheld, ..emitted }
                }
                Action::Dispatch { .. }
                | Action::Cancel(_)
                | Action::Update(_)
                | Action::Merge { .. }
                | Action::Escalate(_)
                | Action::Install(_) => emitted,
            })
            .collect();
        let pending =
            || planned.iter().filter(|emitted| emitted.carried == Carried::Planned).map(|emitted| &emitted.action);
        let directory = self.checkout.inner().clone();
        let moves =
            pending().any(|action| matches!(action, Action::Cancel(_) | Action::Update(_) | Action::Merge { .. }));
        let dispatches: Vec<MutantsDispatch> = pending()
            .filter_map(|action| match action {
                Action::Dispatch { pull, branch } => {
                    Some(MutantsDispatch { branch: branch.clone(), pull: *pull, directory: directory.clone() })
                }
                Action::Cancel(_)
                | Action::Update(_)
                | Action::Merge { .. }
                | Action::Escalate(_)
                | Action::Install(_) => None,
            })
            .collect();
        if moves {
            let (mut cancels, mut updates, mut merges) = (Vec::new(), Vec::new(), Vec::new());
            pending().for_each(|action| match action {
                Action::Cancel(run) => cancels.push(RunCancel { run: *run, directory: directory.clone() }),
                Action::Update(pull) => updates.push(BranchUpdate { pull: *pull, directory: directory.clone() }),
                Action::Merge { pull, head } => {
                    merges.push(PullMerge { pull: *pull, head: *head, directory: directory.clone() });
                }
                Action::Dispatch { .. } | Action::Escalate(_) | Action::Install(_) => {}
            });
            Judged::Moving(Moving { cancels, updates, merges, reconciles: self, planned })
        } else if dispatches.is_empty() {
            Judged::Done(self.ended(Ok(Reconciled(planned))))
        } else {
            Judged::Dispatching(Dispatching { dispatches, reconciles: self, planned })
        }
    }
}

#[steps]
impl<'ground> Reconciling {
    #[asks(local: Read)]
    fn locating(ground: &'ground Ground<'ground>, persistence: Persistence, read: Result<Text, Refusal>) -> Located {
        let local = Local::heard(read);
        let queued = local.queue.map(|file| Read(ground.resolved(&file).file()));
        match (local.checkout.map(|checkout| ground.resolved(&checkout)), queued) {
            (Some(checkout), Some(queue)) => Located::Queueing(Queueing { queue, checkout, persistence }),
            (Some(checkout), None) => {
                let telling = Telling(persistence);
                Located::Observing(Reconciles::begun(checkout, Queue::default(), persistence, Merges::Taken, telling))
            }
            (None, _queue) => Located::Ended(Ended(Err(Failure::Uncheckedout))),
        }
    }
}

#[steps]
impl Reconciling {
    #[asks(queue: Read)]
    fn queueing(checkout: Place, persistence: Persistence, read: Result<Text, Refusal>) -> Queued {
        match Queue::heard(read) {
            Ok(queue) => {
                let telling = Telling(persistence);
                Queued::Observing(Reconciles::begun(checkout, queue, persistence, Merges::Taken, telling))
            }
            Err(failure) => Queued::Ended(Ended(Err(failure))),
        }
    }

    #[asks(pulls: OpenPulls)]
    pub fn observing<K: Edge<Result<Reconciled, Failure>>>(
        reconciles: Reconciles<K>,
        opened: Result<Vec<Open>, Unanswered<JsonFailure>>,
    ) -> Seen<K>
    where
        K::Next: Driven,
    {
        match opened {
            Ok(open) if open.is_empty() => Seen::Done(reconciles.ended(Ok(Reconciled(Vec::new())))),
            Ok(open) => {
                let directory = reconciles.checkout.inner().clone();
                let behind = open
                    .iter()
                    .map(|pull| Compare::Behind { head: pull.head(), directory: directory.clone() })
                    .collect();
                Seen::Comparing(Boxed::new(Comparing { runs: RecentRuns { directory }, behind, reconciles, open }))
            }
            Err(_unobserved) => Seen::Done(reconciles.ended(Err(Failure::Unobserved))),
        }
    }

    #[asks(runs: RecentRuns, behind: Vec<Compare>)]
    pub fn comparing<K: Edge<Result<Reconciled, Failure>>>(
        reconciles: Reconciles<K>,
        open: &[Open],
        ran: Result<Vec<Workflowed>, Unanswered<JsonFailure>>,
        compared: Vec<Result<Compared, Unanswered<JsonFailure>>>,
    ) -> Judged<K>
    where
        K::Next: Driven,
    {
        let Ok(listed) = ran else { return Judged::Done(reconciles.ended(Err(Failure::Unobserved))) };
        let pulls = open.iter().zip(compared).map(|(pull, behind)| Pull {
            number: pull.number(),
            branch: pull.branch().clone(),
            head: pull.head(),
            merge: Reconciling::mergeable(pull, behind),
        });
        let held = open.iter().filter_map(|pull| reconciles.queue.holding(pull)).collect();
        let runs = listed.iter().filter_map(Reconciling::run).collect();
        let observed = Observed { pulls: pulls.collect(), runs, raised: Vec::new(), held, main: None, installed: None };
        let planned: Vec<Emitted> = observed
            .reconciled()
            .into_iter()
            .map(|action| {
                let carried = match (&action, reconciles.merges) {
                    (Action::Merge { .. }, Merges::Withheld) => Carried::Withheld,
                    (
                        Action::Merge { .. }
                        | Action::Dispatch { .. }
                        | Action::Cancel(_)
                        | Action::Update(_)
                        | Action::Escalate(_)
                        | Action::Install(_),
                        _merges,
                    ) => Carried::Planned,
                };
                Emitted { action, carried }
            })
            .collect();
        match reconciles.persistence {
            Persistence::DryRun => Judged::Done(reconciles.ended(Ok(Reconciled(planned)))),
            Persistence::File => reconciles.advanced(planned),
        }
    }

    #[asks(cancels: Vec<RunCancel>, updates: Vec<BranchUpdate>, merges: Vec<PullMerge>)]
    pub fn moving<K: Edge<Result<Reconciled, Failure>>>(
        reconciles: Reconciles<K>,
        planned: Vec<Emitted>,
        cancelled: Vec<Option<Ran>>,
        updated: Vec<Option<Ran>>,
        merged: Vec<Option<Ran>>,
    ) -> Judged<K>
    where
        K::Next: Driven,
    {
        let after_cancels = Emitted::carried(planned, Kind::Cancel, cancelled);
        let after_updates = Emitted::carried(after_cancels, Kind::Update, updated);
        reconciles.advanced(Emitted::carried(after_updates, Kind::Merge, merged))
    }

    #[asks(dispatches: Vec<MutantsDispatch>)]
    pub fn dispatching<K: Edge<Result<Reconciled, Failure>>>(
        reconciles: Reconciles<K>,
        planned: Vec<Emitted>,
        dispatched: Vec<Option<Ran>>,
    ) -> Judged<K>
    where
        K::Next: Driven,
    {
        Judged::Done(reconciles.ended(Ok(Reconciled(Emitted::carried(planned, Kind::Dispatch, dispatched)))))
    }
}

impl Telling {
    fn told(self, reconciled: Result<Reconciled, Failure>) -> Ended<Result<Uttered, Failure>> {
        let Telling(persistence) = self;
        Ended(reconciled.map(|done| {
            let refused = done.0.iter().any(|emitted| emitted.carried == Carried::Refused);
            let ended = match (persistence, refused) {
                (Persistence::File, true) => Err(Failure::Unemitted),
                (Persistence::File, false) | (Persistence::DryRun, true | false) => Ok(Outcome::Reconciled),
            };
            Uttered::new(Shown::said(done), ended)
        }))
    }
}

impl Reconciled {
    pub fn refused(&self) -> impl Iterator<Item = &Action> {
        self.0.iter().filter(|emitted| emitted.carried == Carried::Refused).map(|emitted| &emitted.action)
    }

    pub fn followed(&self) -> Vec<Followed> {
        self.0
            .iter()
            .filter_map(|emitted| match (&emitted.action, emitted.carried) {
                (Action::Update(pull), Carried::Done) => Some(Followed::Updated(*pull)),
                (Action::Update(pull), Carried::Refused) => Some(Followed::Behind(*pull)),
                (Action::Update(_), Carried::Planned | Carried::Withheld)
                | (
                    Action::Dispatch { .. }
                    | Action::Cancel(_)
                    | Action::Merge { .. }
                    | Action::Escalate(_)
                    | Action::Install(_),
                    Carried::Planned | Carried::Done | Carried::Refused | Carried::Withheld,
                ) => None,
            })
            .collect()
    }
}

impl Followed {
    pub fn pull(self) -> PullNumber {
        match self {
            Followed::Updated(pull) | Followed::Behind(pull) => pull,
        }
    }
}

impl Emitted {
    fn carried(planned: Vec<Emitted>, kind: Kind, heard: Vec<Option<Ran>>) -> Vec<Emitted> {
        let succeeded: Vec<bool> =
            heard.into_iter().map(|answer| answer.as_ref().and_then(Ran::succeeded).is_some()).collect();
        let asked = |emitted: &Emitted| emitted.carried == Carried::Planned && Kind::from(&emitted.action) == kind;
        let ranks = planned.iter().scan(0, |seen, emitted| {
            let rank = *seen;
            *seen += usize::from(asked(emitted));
            Some(rank)
        });
        let ranked: Vec<usize> = ranks.collect();
        planned
            .into_iter()
            .zip(ranked)
            .map(|(emitted, rank)| match emitted.carried {
                Carried::Planned if asked(&emitted) => {
                    let done = succeeded.get(rank) == Some(&true);
                    Emitted { carried: if done { Carried::Done } else { Carried::Refused }, ..emitted }
                }
                Carried::Planned | Carried::Done | Carried::Refused | Carried::Withheld => emitted,
            })
            .collect()
    }
}

impl fmt::Display for Reconciled {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|emitted| writeln!(formatter, "{emitted}"))
    }
}

impl fmt::Display for Emitted {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.action {
            Action::Dispatch { pull, branch } => write!(formatter, "dispatch mutants for #{pull} on {branch}"),
            Action::Cancel(run) => write!(formatter, "cancel run {run}"),
            Action::Update(pull) => write!(formatter, "update #{pull} from main"),
            Action::Merge { pull, head } => write!(formatter, "merge #{pull} at {head}"),
            Action::Escalate(raised) => write!(formatter, "escalate #{}: {:?}", raised.pull, raised.cause),
            Action::Install(head) => write!(formatter, "install {head}"),
        }?;
        match self.carried {
            Carried::Planned | Carried::Done => Ok(()),
            Carried::Refused => formatter.write_str(" (refused)"),
            Carried::Withheld => formatter.write_str(" (withheld)"),
        }
    }
}
