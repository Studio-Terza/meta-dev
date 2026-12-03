mod installing;
mod state;

use console_ports::Shown;
use design_ports::{InstalledHead, Unversioned, Versioned};
use dispatch_ports::{Ran, Unanswered};
use file_ports::Text;
use gh_ports::{
    BranchUpdate, Compare, Compared, Found, MainHead, Mergeability, MutantsDispatch, Open, OpenPulls, PullMerge,
    PullNumber, RecentRuns, RunCancel, Workflowed,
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
use crate::cli::request::{InstallStep, Kept, Local, Place, Queue};
use crate::cli::uttered::Uttered;
pub use installing::Begun as Installing;
use state::{Carried, Emitted, Heads};
pub use state::{Followed, Installed, Installs, Merges, Reconciled, Reconciles, Site, Unmade};

#[derive(Debug)]
pub struct Reconciling;

#[derive(Edge, Debug)]
#[edge(on = Result<Reconciled, Failure>, to = Ended<Result<Uttered, Failure>>, by = Telling::told)]
struct Telling(Persistence);

#[derive(Next, Debug)]
enum Located {
    Ended(Ended<Result<Uttered, Failure>>),
    Queueing(Queueing),
    Observing(Boxed<Observing<Telling>>),
}

#[derive(Next, Debug)]
enum Queued {
    Ended(Ended<Result<Uttered, Failure>>),
    Observing(Boxed<Observing<Telling>>),
}

#[derive(Next, Debug)]
pub enum Judged<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    Done(K::Next),
    Comparing(Boxed<Comparing<K>>),
    Moving(Moving<K>),
    Dispatching(Dispatching<K>),
    Installing(Boxed<Installing<K>>),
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

    pub fn taken(ground: &Ground<'_>) -> Installs {
        Installs::Taken(Site { scratch: ground.kept(Kept::Agents), workspace: ground.workspace().clone() })
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> Reconciles<K>
where
    K::Next: Driven,
{
    pub fn begun(
        checkout: Place,
        queue: Queue,
        persistence: Persistence,
        merges: Merges,
        installs: Installs,
        then: K,
    ) -> Observing<K> {
        let directory = checkout.inner().clone();
        let (main, installed) = match &installs {
            Installs::Withheld => (Vec::new(), Vec::new()),
            Installs::Taken(site) => (
                vec![MainHead { directory: directory.clone() }],
                vec![InstalledHead { directory: site.workspace.inner().clone() }],
            ),
        };
        let heads = Heads::default();
        let reconciles = Reconciles { checkout, queue, persistence, merges, installs, heads, unmade: None, then };
        Observing { pulls: OpenPulls { directory }, main, installed, reconciles }
    }

    fn seen(
        self,
        main: Vec<Result<Found, Unanswered<JsonFailure>>>,
        installed: Vec<Result<Versioned, Unanswered<Unversioned>>>,
    ) -> Self {
        let unread = main.iter().any(Result::is_err).then(|| Unmade::from(InstallStep::Observe));
        let heads = Heads {
            main: main.into_iter().find_map(|read| match read {
                Ok(found) => found.head(),
                Err(_unread) => None,
            }),
            installed: installed.into_iter().find_map(|read| read.ignoring(Ignored::Unversioned)).map(Versioned::head),
        };
        Reconciles { heads, unmade: unread, ..self }
    }

    fn judged(self, pulls: Vec<Pull>, runs: Vec<Run>, held: Vec<PullNumber>) -> Judged<K> {
        let Heads { main, installed } = self.heads;
        let observed = Observed { pulls, runs, raised: Vec::new(), held, main, installed };
        let planned: Vec<Emitted> = observed
            .reconciled()
            .into_iter()
            .map(|action| {
                let carried = match (&action, self.merges, &self.installs) {
                    (Action::Merge { .. }, Merges::Withheld, Installs::Withheld | Installs::Taken(_))
                    | (Action::Install(_), Merges::Withheld | Merges::Taken, Installs::Withheld) => Carried::Withheld,
                    (
                        Action::Merge { .. }
                        | Action::Dispatch { .. }
                        | Action::Cancel(_)
                        | Action::Update(_)
                        | Action::Escalate(_)
                        | Action::Install(_),
                        Merges::Withheld | Merges::Taken,
                        Installs::Withheld | Installs::Taken(_),
                    ) => Carried::Planned,
                };
                Emitted { action, carried }
            })
            .collect();
        match self.persistence {
            Persistence::DryRun => Judged::Done(self.ended(Ok(planned))),
            Persistence::File => self.advanced(planned),
        }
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
        let built = pending().find_map(|action| match action {
            Action::Install(main) => Some(*main),
            Action::Dispatch { .. }
            | Action::Cancel(_)
            | Action::Update(_)
            | Action::Merge { .. }
            | Action::Escalate(_) => None,
        });
        let install = match &self.installs {
            Installs::Taken(site) => built.map(|main| (main, site.clone())),
            Installs::Withheld => None,
        };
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
        } else if !dispatches.is_empty() {
            Judged::Dispatching(Dispatching { dispatches, reconciles: self, planned })
        } else if let Some((main, site)) = install {
            Judged::Installing(Boxed::new(Installing::started(self, planned, main, site)))
        } else {
            Judged::Done(self.ended(Ok(planned)))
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
            (Some(checkout), Some(queue)) => {
                Located::Queueing(Queueing { queue, checkout, persistence, installs: Reconciling::taken(ground) })
            }
            (Some(checkout), None) => {
                let telling = Telling(persistence);
                let installs = Reconciling::taken(ground);
                let queue = Queue::default();
                let begun = Reconciles::begun(checkout, queue, persistence, Merges::Taken, installs, telling);
                Located::Observing(Boxed::new(begun))
            }
            (None, _queue) => Located::Ended(Ended(Err(Failure::Uncheckedout))),
        }
    }
}

#[steps]
impl Reconciling {
    #[asks(queue: Read)]
    fn queueing(checkout: Place, persistence: Persistence, installs: Installs, read: Result<Text, Refusal>) -> Queued {
        match Queue::heard(read) {
            Ok(queue) => {
                let telling = Telling(persistence);
                let begun = Reconciles::begun(checkout, queue, persistence, Merges::Taken, installs, telling);
                Queued::Observing(Boxed::new(begun))
            }
            Err(failure) => Queued::Ended(Ended(Err(failure))),
        }
    }

    #[asks(pulls: OpenPulls, main: Vec<MainHead>, installed: Vec<InstalledHead>)]
    pub fn observing<K: Edge<Result<Reconciled, Failure>>>(
        reconciles: Reconciles<K>,
        opened: Result<Vec<Open>, Unanswered<JsonFailure>>,
        main: Vec<Result<Found, Unanswered<JsonFailure>>>,
        installed: Vec<Result<Versioned, Unanswered<Unversioned>>>,
    ) -> Judged<K>
    where
        K::Next: Driven,
    {
        let seen = reconciles.seen(main, installed);
        match opened {
            Ok(open) if open.is_empty() => seen.judged(Vec::new(), Vec::new(), Vec::new()),
            Ok(open) => {
                let directory = seen.checkout.inner().clone();
                let behind = open
                    .iter()
                    .map(|pull| Compare::Behind { head: pull.head(), directory: directory.clone() })
                    .collect();
                let runs = RecentRuns { directory };
                Judged::Comparing(Boxed::new(Comparing { runs, behind, reconciles: seen, open }))
            }
            Err(_unobserved) => Judged::Done(seen.ended(Err(Failure::Unobserved))),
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
        reconciles.judged(pulls.collect(), runs, held)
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
        reconciles.advanced(Emitted::carried(planned, Kind::Dispatch, dispatched))
    }
}

impl Telling {
    fn told(self, reconciled: Result<Reconciled, Failure>) -> Ended<Result<Uttered, Failure>> {
        let Telling(persistence) = self;
        Ended(reconciled.map(|done| {
            let refused = done.refused().next().is_some() || done.installed().is_err();
            let ended = match (persistence, refused) {
                (Persistence::File, true) => Err(Failure::Unemitted),
                (Persistence::File, false) | (Persistence::DryRun, true | false) => Ok(Outcome::Reconciled),
            };
            Uttered::new(Shown::said(done), ended)
        }))
    }
}
