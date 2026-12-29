mod installing;
mod state;

use std::collections::BTreeSet;
use std::convert::Infallible;

use design_ports::{InstalledHead, Unversioned, Versioned};
use dispatch_ports::{Ran, Unanswered};
use gh_ports::{
    BranchUpdate, ChecksList, Closed, ClosedPulls, Compare, Compared, Found, MainHead, Mergeability, MutantsDispatch,
    Open, OpenPulls, PullDiff, PullFiles, PullMerge, PullNumber, RecentRuns, RunCancel, Workflowed,
};
use git_ports::{Blame, Branch, BranchDelete, Checkouts, Fetch, Log, WorktreeList, WorktreeRemove};
use invariants::Ignoring;
use json_ports::JsonFailure;
use machine::{Both, Boxed, Driven, Edge, Ended, Lock, Read, Refusal, Request, State, Unlock};
use machine_derive::{Asking, Next};
use newtype::{Newtype, Wrapping};
use reconcile::{Attempt, Landed, Mergeable, Observed, Pull, Raised, Run};
use timer_ports::Wall;

use super::super::Ground;
use super::super::persistence::Persistence;
use super::emit::{Applied, Applying, Patched};
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{
    Barred, Diffed, Given, InstallStep, Judgment, Kept, Local, Measuring, Misses, Origin, Place, Queue, Spec, Traced,
};
use crate::cli::uttered::Uttered;
pub use installing::Begun as Installing;
use state::{Carrying, Heads, Heard, Unlocking};
pub use state::{Escalations, Ledger, Merges, Reconciled, Reconciles, Seat, Site, Unmade};

#[derive(Debug)]
pub struct Reconciling(pub Persistence);

#[derive(Debug)]
pub struct Reconcile<K> {
    pub local: Local,
    pub persistence: Persistence,
    pub merges: Merges,
    pub then: K,
}

#[derive(Debug)]
struct Seated<K> {
    seat: Seat,
    persistence: Persistence,
    merges: Merges,
    installs: Site,
    escalations: Escalations,
    then: K,
}

#[derive(Debug)]
pub struct Telling(Persistence);

#[derive(Debug)]
struct Seen {
    installed: Vec<Result<Versioned, Unanswered<Unversioned>>>,
    closed: Vec<Result<Vec<Closed>, Unanswered<JsonFailure>>>,
    worktrees: Vec<Result<Checkouts, Unanswered<Infallible>>>,
}

#[derive(Next, Debug)]
pub enum Located<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    Ended(K::Next),
    Queueing(Boxed<Queueing<K>>),
    Locking(Boxed<Locking<K>>),
}

#[derive(Next, Debug)]
pub enum Queued<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    Ended(K::Next),
    Locking(Boxed<Locking<K>>),
}

#[derive(Next, Debug)]
pub enum Seized<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    Yielded(K::Next),
    Observing(Boxed<Observing<K>>),
}

#[derive(Next, Debug)]
pub enum Judged<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    Done(Unlocking<K>),
    Comparing(Boxed<Comparing<K>>),
    Viewing(Boxed<Viewing<K>>),
    Reading(Boxed<Reading<K>>),
    Logging(Boxed<Logging<K>>),
    Moving(Moving<K>),
    Dispatching(Dispatching<K>),
    Queuing(Boxed<Applying<Queuing<K>>>),
    Removing(Removing<K>),
    Installing(Boxed<Installing<K>>),
}

#[derive(Debug)]
pub struct Queuing<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    reconciles: Reconciles<K>,
    planned: Carrying,
}

impl<K: Edge<Result<Reconciled, Failure>>> Edge<Applied> for Queuing<K>
where
    K::Next: Driven,
{
    type Next = Judged<K>;

    fn take(self, applied: Applied) -> Judged<K> {
        let Queuing { reconciles, planned } = self;
        Reconciles { missed: Vec::new(), churned: Vec::new(), ..reconciles }.advanced(planned.queued(applied))
    }
}

impl<'ground> Edge<&'ground Ground> for Reconciling {
    type Next = Locating<'ground>;

    fn take(self, ground: &'ground Ground) -> Locating<'ground> {
        let Reconciling(persistence) = self;
        Locating { local: Read(ground.kept(Kept::Local).file()), ground, persistence }
    }
}

impl Reconciling {
    fn mergeable(open: &Open, compared: Result<Compared, Unanswered<JsonFailure>>) -> Mergeable {
        let behind = compared.ignoring(Ignored::Uncompared).and_then(Compared::behind);
        match (open.mergeable(), behind) {
            (Mergeability::Conflicting, _behind) => Mergeable::Conflicting,
            (Mergeability::Clean | Mergeability::Unknown, Some(_lacking)) => Mergeable::Behind,
            (Mergeability::Clean | Mergeability::Unknown, None) => Mergeable::Clean,
        }
    }

    fn run(listed: &Workflowed, now: Wall) -> Option<Run> {
        let branch = Branch::try_from(listed.branch().as_ref().to_owned()).ignoring(Ignored::Unbranched)?;
        Some(Run {
            id: listed.id(),
            branch,
            head: listed.head(),
            workflow: listed.workflow(),
            attempt: Attempt::new(listed.attempt()),
            status: listed.status(),
            since: now.since(listed.updated()),
        })
    }

    fn landed(closed: &Closed, now: Wall) -> Option<Landed> {
        let branch = Branch::try_from(closed.branch().as_ref().to_owned()).ignoring(Ignored::Unbranched)?;
        let merged = closed.merged().map(|at| now.since(at));
        Some(Landed { number: closed.number(), branch, head: closed.head(), merged })
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> Edge<&Ground> for Reconcile<K>
where
    K::Next: Driven,
{
    type Next = Located<K>;

    fn take(self, ground: &Ground) -> Located<K> {
        let Reconcile { local, persistence, merges, then } = self;
        let lock = ground.kept(Kept::Reconcile);
        let configured =
            local.origin(|given| ground.resolved(given)).map(|origin| Seat { origin, now: ground.now(), lock });
        let queued = local.queue.map(|file| ground.resolved(&file));
        let installs = Site { scratch: ground.kept(Kept::Agents), workspace: ground.workspace().clone() };
        match (configured, queued) {
            (Some(seat), Some(file)) => {
                let queue = Read(file.file());
                let escalations = Escalations::Taken(Ledger { file, from: ground.rendered(&seat.origin.checkout) });
                let seated = Seated { seat, persistence, merges, installs, escalations, then };
                Located::Queueing(Boxed::new(Queueing { queue, seated }))
            }
            (Some(seat), None) => {
                let seated = Seated { seat, persistence, merges, installs, escalations: Escalations::Withheld, then };
                Located::Locking(Boxed::new(seated.take(Queue::default())))
            }
            (None, _queue) => Located::Ended(then.take(Err(Failure::Uncheckedout))),
        }
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> Edge<Queue> for Seated<K>
where
    K::Next: Driven,
{
    type Next = Locking<K>;

    fn take(self, queue: Queue) -> Locking<K> {
        let Seated { seat, persistence, merges, installs, escalations, then } = self;
        let Seat { origin, now, lock: place } = seat;
        let lock = (persistence == Persistence::File).then(|| Lock(place.file()));
        let directory = origin.checkout.inner().clone();
        let repository = origin.repository.clone();
        let (main, installed, landed, worktrees) = (
            vec![MainHead { repository: repository.clone(), directory: directory.clone() }],
            vec![InstalledHead { directory: installs.workspace.inner().clone() }],
            vec![ClosedPulls { repository: repository.clone(), directory: directory.clone() }],
            vec![WorktreeList { directory: directory.clone() }],
        );
        let heads = Heads::default();
        let (unmade, missed, churned) = (None, Vec::new(), Vec::new());
        let unlock = None;
        let reconciles = Reconciles {
            origin,
            now,
            unlock,
            queue,
            persistence,
            merges,
            installs,
            escalations,
            heads,
            unmade,
            missed,
            churned,
            then,
        };
        let pulls = OpenPulls { repository, directory };
        Locking { lock, observing: Observing { pulls, main, installed, closed: landed, worktrees, reconciles } }
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> Reconciles<K>
where
    K::Next: Driven,
{
    fn seen(self, main: Vec<Result<Found, Unanswered<JsonFailure>>>, seen: Seen) -> Self {
        let unread = main.iter().any(Result::is_err).then(|| Unmade::from(InstallStep::Observe));
        let Seen { installed, closed: read_closed, worktrees: read_worktrees } = seen;
        let closed = read_closed.into_iter().filter_map(|read| read.ignoring(Ignored::Unremoved)).flatten();
        let worktrees = read_worktrees.into_iter().filter_map(|read| read.ignoring(Ignored::Unremoved));
        let heads = Heads {
            main: main.into_iter().find_map(|read| match read {
                Ok(found) => found.head(),
                Err(_unread) => None,
            }),
            installed: installed.into_iter().find_map(|read| read.ignoring(Ignored::Unversioned)).map(Versioned::head),
            landed: closed.filter_map(|landed| Reconciling::landed(&landed, self.now)).collect(),
            checkouts: worktrees.flatten().collect(),
        };
        Reconciles { heads, unmade: unread, ..self }
    }

    fn judged(self, pulls: Vec<Pull>, runs: Vec<Run>, held: Vec<PullNumber>) -> Judged<K> {
        let Heads { main, installed, landed, checkouts } = self.heads.clone();
        let escalated = self.queue.raised();
        let observed = Observed { pulls, runs, escalated, held, main, installed, landed, checkouts };
        let planned = Carrying::new(observed.reconciled(), &self.merges, &self.escalations);
        let merging: Vec<PullNumber> = planned.merges().map(|merge| merge.pull).collect();
        match (&self.merges, merging.is_empty()) {
            (Merges::Taken { specs: Some(specs) }, false) => {
                let Origin { checkout, repository } = &self.origin;
                let views = merging
                    .iter()
                    .map(|pull| PullFiles {
                        pull: *pull,
                        repository: repository.clone(),
                        directory: checkout.inner().clone(),
                    })
                    .collect();
                let checks = merging
                    .iter()
                    .map(|pull| ChecksList {
                        pull: *pull,
                        repository: repository.clone(),
                        directory: checkout.inner().clone(),
                    })
                    .collect();
                let diffs = merging
                    .iter()
                    .map(|pull| PullDiff {
                        pull: *pull,
                        repository: repository.clone(),
                        directory: checkout.inner().clone(),
                    })
                    .collect();
                let fetch = Fetch { directory: checkout.inner().clone() };
                let folder = specs.clone();
                let viewing = Viewing { views, checks, diffs, fetch, reconciles: self, planned, merging, folder };
                Judged::Viewing(Boxed::new(viewing))
            }
            (Merges::Taken { .. } | Merges::Withheld, _) => self.advanced(planned),
        }
    }

    fn judging(self, planned: Carrying, barred: &[Barred], specs: &[Spec]) -> Judged<K> {
        let judged: Vec<(PullNumber, Judgment)> = barred.iter().map(|bars| (bars.pull(), bars.judged(specs))).collect();
        let refusing = judged.iter().filter(|(_pull, judgment)| matches!(judgment, Judgment::Refused(_)));
        let refused: Vec<PullNumber> = refusing.map(|(pull, _judgment)| *pull).collect();
        let fresh = judged.into_iter().filter_map(|(pull, judgment)| match judgment {
            Judgment::Clear => None,
            Judgment::Refused(missed) | Judgment::Signalled(missed) => Some(Misses { pull, missed }),
        });
        let missed = self.missed.iter().cloned().chain(fresh).collect();
        Reconciles { missed, ..self }.advanced(planned.barred(&refused))
    }

    fn advanced(self, planned: Carrying) -> Judged<K> {
        let carrying = self.persistence == Persistence::File;
        let Origin { checkout, repository } = &self.origin;
        let at = checkout.inner();
        let cancels: Vec<RunCancel> = planned
            .cancels()
            .filter(|_run| carrying)
            .map(|run| RunCancel { run: *run, repository: repository.clone(), directory: at.clone() })
            .collect();
        let updates: Vec<BranchUpdate> = planned
            .updates()
            .filter(|_pull| carrying)
            .map(|pull| BranchUpdate { pull: *pull, repository: repository.clone(), directory: at.clone() })
            .collect();
        let merges: Vec<PullMerge> = planned
            .merges()
            .filter(|_merge| carrying)
            .map(|merge| PullMerge {
                pull: merge.pull,
                head: merge.head,
                repository: repository.clone(),
                directory: at.clone(),
            })
            .collect();
        let dispatches: Vec<MutantsDispatch> = planned
            .dispatches()
            .filter(|_dispatch| carrying)
            .map(|dispatch| MutantsDispatch {
                branch: dispatch.branch.clone(),
                pull: dispatch.pull,
                repository: repository.clone(),
                directory: at.clone(),
            })
            .collect();
        let raised: Vec<Raised> = planned.escalations().filter(|_raised| carrying).cloned().collect();
        let (removals, branches): (Vec<WorktreeRemove>, Vec<Branch>) = planned
            .removals()
            .filter(|_removal| carrying)
            .map(|removal| (WorktreeRemove::Here { directory: removal.checkout.clone() }, removal.branch.clone()))
            .unzip();
        let install = planned.install().filter(|_main| carrying);
        let raising = match &self.escalations {
            Escalations::Taken(ledger) => {
                let quiet = raised.is_empty() && self.missed.is_empty() && self.churned.is_empty();
                (carrying && !quiet).then(|| Patched {
                    file: ledger.file.clone(),
                    patch: self.queue.raising(&raised, &self.missed, &self.churned, &ledger.from),
                })
            }
            Escalations::Withheld => None,
        };
        if !(cancels.is_empty() && updates.is_empty() && merges.is_empty()) {
            Judged::Moving(Moving { cancels, updates, merges, reconciles: self, planned })
        } else if !dispatches.is_empty() {
            Judged::Dispatching(Dispatching { dispatches, reconciles: self, planned })
        } else if let Some(patched) = raising {
            Judged::Queuing(Boxed::new(patched.take(Queuing { reconciles: self, planned })))
        } else if !removals.is_empty() {
            Judged::Removing(Removing { removals, reconciles: self, planned, branches })
        } else if let Some(main) = install {
            Judged::Installing(Boxed::new(Queuing { reconciles: self, planned }.take(main)))
        } else {
            Judged::Done(self.ended(Ok(planned)))
        }
    }
}

#[derive(Asking, Debug)]
pub struct Locating<'ground> {
    #[asks]
    local: Read,
    ground: &'ground Ground,
    persistence: Persistence,
}

#[derive(Asking, Debug)]
pub struct Queueing<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    queue: Read,
    seated: Seated<K>,
}

#[derive(Asking, Debug)]
pub struct Locking<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    lock: Option<Lock>,
    observing: Observing<K>,
}

#[derive(Asking, Debug)]
pub struct Observing<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    pulls: OpenPulls,
    #[asks]
    main: Vec<MainHead>,
    #[asks]
    installed: Vec<InstalledHead>,
    #[asks]
    closed: Vec<ClosedPulls>,
    #[asks]
    worktrees: Vec<WorktreeList>,
    reconciles: Reconciles<K>,
}

#[derive(Asking, Debug)]
pub struct Comparing<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    runs: RecentRuns,
    #[asks]
    behind: Vec<Compare>,
    reconciles: Reconciles<K>,
    open: Vec<Open>,
}

#[derive(Asking, Debug)]
pub struct Viewing<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    views: Vec<PullFiles>,
    #[asks]
    checks: Vec<ChecksList>,
    #[asks]
    diffs: Vec<PullDiff>,
    #[asks]
    fetch: Fetch,
    reconciles: Reconciles<K>,
    planned: Carrying,
    merging: Vec<PullNumber>,
    folder: Place,
}

#[derive(Asking, Debug)]
pub struct Reading<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    specs: Vec<Read>,
    #[asks]
    blames: Vec<Blame>,
    reconciles: Reconciles<K>,
    planned: Carrying,
    barred: Vec<Barred>,
    measuring: Measuring,
}

#[derive(Asking, Debug)]
pub struct Logging<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    logs: Vec<Log>,
    traced: Traced,
    reconciles: Reconciles<K>,
    planned: Carrying,
    barred: Vec<Barred>,
    specs: Vec<Spec>,
}

#[derive(Asking, Debug)]
pub struct Moving<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    cancels: Vec<RunCancel>,
    #[asks]
    updates: Vec<BranchUpdate>,
    #[asks]
    merges: Vec<PullMerge>,
    reconciles: Reconciles<K>,
    planned: Carrying,
}

#[derive(Asking, Debug)]
pub struct Dispatching<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    dispatches: Vec<MutantsDispatch>,
    reconciles: Reconciles<K>,
    planned: Carrying,
}

#[derive(Asking, Debug)]
pub struct Removing<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    removals: Vec<WorktreeRemove>,
    reconciles: Reconciles<K>,
    planned: Carrying,
    branches: Vec<Branch>,
}

#[derive(Asking, Debug)]
pub struct Deleting<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    deletions: Vec<BranchDelete>,
    reconciles: Reconciles<K>,
    planned: Carrying,
    removed: Vec<Option<Ran>>,
}

impl State for Locating<'_> {
    type Next = Located<Telling>;

    fn next(self, read: <Self::Asks as Request>::Answer) -> Located<Telling> {
        let Locating { ground, persistence, .. } = self;
        let local = Local::heard(read);
        let merges = Merges::Taken { specs: local.specs.as_ref().map(|folder| ground.resolved(folder)) };
        Reconcile { local, persistence, merges, then: Telling(persistence) }.take(ground)
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Queueing<K>
where
    K::Next: Driven,
{
    type Next = Queued<K>;

    fn next(self, read: <Self::Asks as Request>::Answer) -> Queued<K> {
        let Queueing { seated, .. } = self;
        match Queue::heard(read) {
            Ok(queue) => Queued::Locking(Boxed::new(seated.take(queue))),
            Err(failure) => Queued::Ended(seated.then.take(Err(failure))),
        }
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Locking<K>
where
    K::Next: Driven,
{
    type Next = Seized<K>;

    fn next(self, locked: <Self::Asks as Request>::Answer) -> Seized<K> {
        let Locking { lock, observing } = self;
        match locked {
            None => Seized::Observing(Boxed::new(observing)),
            Some(Ok(_held)) => {
                let reconciles = Reconciles { unlock: lock.map(|Lock(file)| Unlock(file)), ..observing.reconciles };
                Seized::Observing(Boxed::new(Observing { reconciles, ..observing }))
            }
            Some(Err(Refusal::Taken)) => Seized::Yielded(observing.reconciles.yielded()),
            Some(Err(refused)) => Seized::Yielded(observing.reconciles.then.take(Err(Failure::Unlockable(refused)))),
        }
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Observing<K>
where
    K::Next: Driven,
{
    type Next = Judged<K>;

    fn next(
        self,
        Both(opened, Both(main, Both(installed, Both(closed, worktrees)))): <Self::Asks as Request>::Answer,
    ) -> Judged<K> {
        let seen = self.reconciles.seen(main, Seen { installed, closed, worktrees });
        match opened {
            Ok(open) if open.is_empty() => seen.judged(Vec::new(), Vec::new(), Vec::new()),
            Ok(open) => {
                let Origin { checkout, repository } = seen.origin.clone();
                let directory = checkout.inner().clone();
                let behind = open
                    .iter()
                    .map(|pull| Compare::Behind {
                        head: pull.head(),
                        repository: repository.clone(),
                        directory: directory.clone(),
                    })
                    .collect();
                let runs = RecentRuns { repository, directory };
                Judged::Comparing(Boxed::new(Comparing { runs, behind, reconciles: seen, open }))
            }
            Err(_unobserved) => Judged::Done(seen.ended(Err(Failure::Unobserved))),
        }
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Comparing<K>
where
    K::Next: Driven,
{
    type Next = Judged<K>;

    fn next(self, Both(ran, compared): <Self::Asks as Request>::Answer) -> Judged<K> {
        let Comparing { reconciles, open, .. } = self;
        let Ok(listed) = ran else { return Judged::Done(reconciles.ended(Err(Failure::Unobserved))) };
        let pulls = open.iter().zip(compared).map(|(pull, behind)| Pull {
            number: pull.number(),
            branch: pull.branch().clone(),
            head: pull.head(),
            merge: Reconciling::mergeable(pull, behind),
        });
        let held = open.iter().filter_map(|pull| reconciles.queue.holding(pull)).collect();
        let runs = listed.iter().filter_map(|run| Reconciling::run(run, reconciles.now)).collect();
        reconciles.judged(pulls.collect(), runs, held)
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Viewing<K>
where
    K::Next: Driven,
{
    type Next = Judged<K>;

    fn next(self, Both(viewed, Both(listed, Both(diffs, _fetched))): <Self::Asks as Request>::Answer) -> Judged<K> {
        let Viewing { reconciles, planned, merging, folder, .. } = self;
        let diffed: Vec<Diffed> = merging.iter().zip(diffs).map(|(pull, diff)| Diffed { pull: *pull, diff }).collect();
        let answered: Vec<_> = merging.iter().zip(viewed.into_iter().zip(listed)).collect();
        let unread: Vec<_> = answered
            .iter()
            .filter(|(_pull, (view, checks))| view.is_err() || checks.is_err())
            .map(|(pull, _answers)| **pull)
            .collect();
        let barred: Vec<_> = answered
            .into_iter()
            .filter_map(|(pull, answers)| match answers {
                (Ok(view), Ok(checks)) => Some(Barred::new(*pull, view, &checks)),
                (Err(_unanswered), _) | (_, Err(_unanswered)) => None,
            })
            .collect();
        let files: BTreeSet<Given> = barred.iter().flat_map(Barred::files).collect();
        let specs = files.iter().map(|file| Read(folder.joined(file).file())).collect();
        let held = planned.barred(&unread);
        let directory = reconciles.origin.checkout.inner();
        let main = reconciles.heads.main;
        let measuring = Measuring::new(&barred, diffed, &reconciles.queue, main, directory);
        let blames = measuring.blames();
        Judged::Reading(Boxed::new(Reading { specs, blames, reconciles, planned: held, barred, measuring }))
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Reading<K>
where
    K::Next: Driven,
{
    type Next = Judged<K>;

    fn next(self, Both(read, blamed): <Self::Asks as Request>::Answer) -> Judged<K> {
        let Reading { reconciles, planned, barred, measuring, .. } = self;
        let specs = Barred::specs(read);
        let traced = measuring.traced(blamed);
        let logs = traced.logs(reconciles.origin.checkout.inner());
        if logs.is_empty() {
            reconciles.judging(planned, &barred, &specs)
        } else {
            Judged::Logging(Boxed::new(Logging { logs, traced, reconciles, planned, barred, specs }))
        }
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Logging<K>
where
    K::Next: Driven,
{
    type Next = Judged<K>;

    fn next(self, logged: <Self::Asks as Request>::Answer) -> Judged<K> {
        let Logging { logs, traced, reconciles, planned, barred, specs } = self;
        let fresh = traced.churned(&logs, logged);
        let churned = reconciles.churned.iter().cloned().chain(fresh).collect();
        Reconciles { churned, ..reconciles }.judging(planned, &barred, &specs)
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Moving<K>
where
    K::Next: Driven,
{
    type Next = Judged<K>;

    fn next(self, Both(cancelled, Both(updated, merged)): <Self::Asks as Request>::Answer) -> Judged<K> {
        let Moving { reconciles, planned, .. } = self;
        reconciles.advanced(planned.heard(Heard::Moved { cancelled, updated, merged }))
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Dispatching<K>
where
    K::Next: Driven,
{
    type Next = Judged<K>;

    fn next(self, dispatched: <Self::Asks as Request>::Answer) -> Judged<K> {
        let Dispatching { reconciles, planned, .. } = self;
        reconciles.advanced(planned.heard(Heard::Dispatched(dispatched)))
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Removing<K>
where
    K::Next: Driven,
{
    type Next = Deleting<K>;

    fn next(self, removed: <Self::Asks as Request>::Answer) -> Deleting<K> {
        let Removing { reconciles, planned, branches, .. } = self;
        let gone =
            branches.into_iter().zip(&removed).filter(|(_branch, ran)| ran.as_ref().and_then(Ran::succeeded).is_some());
        let directory = reconciles.origin.checkout.inner().clone();
        let deletions = gone.map(|(branch, _ran)| BranchDelete { branch, directory: directory.clone() }).collect();
        Deleting { deletions, reconciles, planned, removed }
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Deleting<K>
where
    K::Next: Driven,
{
    type Next = Judged<K>;

    fn next(self, deleted: <Self::Asks as Request>::Answer) -> Judged<K> {
        let Deleting { reconciles, planned, removed, .. } = self;
        let released = removed
            .into_iter()
            .scan(deleted.into_iter(), |deletions, ran| {
                Some(ran.filter(|worktree| worktree.succeeded().is_some()).and_then(|_gone| deletions.next().flatten()))
            })
            .collect();
        reconciles.advanced(planned.heard(Heard::Removed(released)))
    }
}

impl Edge<Result<Reconciled, Failure>> for Telling {
    type Next = Ended<Result<Uttered, Failure>>;

    fn take(self, reconciled: Result<Reconciled, Failure>) -> Ended<Result<Uttered, Failure>> {
        let Telling(persistence) = self;
        Ended(reconciled.map(|done| {
            let refused = done.completed().is_err() || done.installed().is_err();
            let ended = match (persistence, refused) {
                (Persistence::File, true) => Err(Failure::Unemitted),
                (Persistence::File, false) | (Persistence::DryRun, true | false) => Ok(Outcome::Reconciled),
            };
            Uttered::new(done.shown(), ended)
        }))
    }
}
