mod installing;
mod state;

use cites::Cites;
use design_ports::{InstalledHead, Versioned};
use dispatch_ports::{Ran, Unanswered};
use gh_ports::{
    BranchUpdate, ChecksList, ClosedPulls, CommitSha, Compare, Compared, Conclusion, Found, HeadName, MainHead,
    Mergeability, MutantsDispatch, OpenPulls, Progress, PullDiff, PullFiles, PullMerge, PullNumber, RecentRuns,
    RunCancel, RunId, RunStatus, Workflow,
};
use git_ports::{Blame, Branch, BranchDelete, Fetch, Log, Tip, WorktreeList, WorktreeRemove};
use invariants::Ignoring;
use json_ports::JsonFailure;
use machine::{Boxed, Driven, Edge, Ended, Lock, Read, Refusal, State, Written};
use machine_derive::{Asking, Next};
use newtype::Wrapping;
use reconcile::{Attempt, Build, Landed, Landings, Mergeable, Pull, Run, Runs, Tried};

use super::super::Ground;
use super::super::persistence::Persistence;
use super::emit::Applying;
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{
    Barred, Cause, Diffed, InstallStep, Judgment, Kept, Local, Measuring, Origin, Place, Queue, Raising, Spec, Traced,
    Viewed,
};
use crate::cli::uttered::Uttered;
pub use installing::Begun as Installing;
use installing::Site;
use state::{Carrying, Decided, Ending, Escalations, Heard, Merged, Removal, Unlocking};
pub use state::{Reconciled, Unmade};

#[derive(Debug)]
pub struct Reconciling(Persistence);

#[derive(Debug, serde::Deserialize)]
pub struct Open {
    number: PullNumber,
    #[serde(rename = "headRefOid")]
    head: CommitSha,
    #[serde(rename = "headRefName")]
    branch: Branch,
    mergeable: Mergeability,
    #[serde(default)]
    body: Cites,
}

#[derive(Debug, serde::Deserialize)]
pub struct Closed {
    number: PullNumber,
    #[serde(rename = "headRefName")]
    branch: HeadName,
    #[serde(rename = "headRefOid")]
    head: CommitSha,
}

#[derive(Debug, serde::Deserialize)]
pub struct Gated {
    #[serde(rename = "databaseId")]
    id: RunId,
    #[serde(rename = "headBranch")]
    branch: HeadName,
    #[serde(rename = "headSha")]
    head: CommitSha,
    #[serde(rename = "workflowName")]
    workflow: Workflow,
    attempt: Tried,
    status: Progress,
    conclusion: Conclusion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pass {
    DryRun,
    Whole,
    Unmerged,
}

#[derive(Debug)]
pub struct Reconcile<K> {
    local: Local,
    pass: Pass,
    then: K,
}

#[derive(Debug)]
struct Reconciles<K> {
    origin: Origin,
    pass: Pass,
    specs: Option<Place>,
    queue: Queue,
    site: Site,
    escalations: Escalations,
    main: Option<CommitSha>,
    ending: Ending<K>,
}

#[derive(Debug)]
pub struct Telling(Persistence);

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

impl<K: Edge<Result<Reconciled, Failure>>> Edge<Result<Written, Failure>> for Queuing<K>
where
    K::Next: Driven,
{
    type Next = Judged<K>;

    fn take(self, queued: Result<Written, Failure>) -> Judged<K> {
        let Queuing { reconciles, planned } = self;
        let escalations = reconciles.escalations.settled();
        Reconciles { escalations, ..reconciles }.advanced(planned.queued(&queued))
    }
}

impl<'ground> Edge<&'ground Ground> for Reconciling {
    type Next = Locating<'ground>;

    fn take(self, ground: &'ground Ground) -> Locating<'ground> {
        let Reconciling(persistence) = self;
        Locating { local: Read::new(ground.kept(Kept::Local).file()), ground, persistence }
    }
}

impl Reconciling {
    pub fn new(persistence: Persistence) -> Reconciling {
        Reconciling(persistence)
    }

    fn tip(named: &HeadName, head: CommitSha) -> Option<Tip> {
        let branch = Branch::try_from(named.inner().clone()).ignoring(Ignored::Unbranched)?;
        Some(Tip::new(branch, head))
    }
}

impl Open {
    fn tip(&self) -> Tip {
        Tip::new(self.branch.clone(), self.head)
    }

    fn compared(&self, compared: Result<Compared, Unanswered<JsonFailure>>) -> Pull {
        let behind = compared.ignoring(Ignored::Uncompared).and_then(Compared::behind);
        let mergeable = match (self.mergeable, behind) {
            (Mergeability::Conflicting, _behind) => Mergeable::Conflicting,
            (Mergeability::Clean | Mergeability::Unknown, Some(_lacking)) => Mergeable::Behind,
            (Mergeability::Clean | Mergeability::Unknown, None) => Mergeable::Clean,
        };
        Pull::new(self.tip(), mergeable)
    }
}

impl Closed {
    fn landed(&self) -> Option<Landed> {
        Some(Landed::new(self.number, Reconciling::tip(&self.branch, self.head)?))
    }
}

impl Gated {
    fn run(&self) -> Option<Run> {
        let tip = Reconciling::tip(&self.branch, self.head)?;
        let status = RunStatus::concluded(self.status, self.conclusion);
        Some(Run::new(self.id, tip, self.workflow, Attempt::new(self.attempt, status)))
    }
}

impl From<Persistence> for Pass {
    fn from(persistence: Persistence) -> Pass {
        match persistence {
            Persistence::File => Pass::Whole,
            Persistence::DryRun => Pass::DryRun,
        }
    }
}

impl Pass {
    fn locking(self, place: &Place) -> Option<Lock> {
        match self {
            Pass::DryRun => None,
            Pass::Whole | Pass::Unmerged => Some(Lock::new(place.file())),
        }
    }

    fn merging(self) -> Merged {
        match self {
            Pass::DryRun | Pass::Whole => Merged::Planned,
            Pass::Unmerged => Merged::Withheld,
        }
    }
}

impl<K> Reconcile<K> {
    pub fn new(local: Local, pass: Pass, then: K) -> Reconcile<K> {
        Reconcile { local, pass, then }
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> Edge<&Ground> for Reconcile<K>
where
    K::Next: Driven,
{
    type Next = Located<K>;

    fn take(self, ground: &Ground) -> Located<K> {
        let Reconcile { local, pass, then } = self;
        let Some(origin) = ground.origin(&local) else {
            return Located::Ended(then.take(Err(Failure::Uncheckedout)));
        };
        let lock = pass.locking(&ground.kept(Kept::Reconcile));
        let queued = ground.queue(&local);
        let escalations = Escalations::new(queued.clone(), ground.origined(&origin));
        let (specs, site, ending) = (ground.specs(&local), Site::new(ground), Ending::new(then));
        let queue = Queue::default();
        let reconciles = Reconciles { origin, pass, specs, queue, site, escalations, main: None, ending };
        match queued {
            Some(file) => Located::Queueing(Boxed::new(Queueing { queue: Read::new(file.file()), lock, reconciles })),
            None => Located::Locking(Boxed::new(reconciles.locking(lock))),
        }
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> Reconciles<K>
where
    K::Next: Driven,
{
    fn locking(self, lock: Option<Lock>) -> Locking<K> {
        let observing = Observing {
            pulls: self.origin.open(),
            main: vec![self.origin.main()],
            installed: vec![self.site.installed()],
            closed: vec![self.origin.closed()],
            worktrees: vec![self.origin.worktrees()],
            reconciles: self,
        };
        Locking { lock, observing }
    }

    fn seen(self, main: Vec<Result<Found, Unanswered<JsonFailure>>>) -> Self {
        let unread = main.iter().any(Result::is_err).then(|| Unmade::from(InstallStep::Observe));
        let head = main.into_iter().find_map(|read| match read {
            Ok(found) => found.head(),
            Err(_unread) => None,
        });
        Reconciles { main: head, ending: self.ending.unread(unread), ..self }
    }

    fn judged(self, planned: Carrying) -> Judged<K> {
        let merging = planned.merging();
        match (&self.specs, merging.is_empty()) {
            (Some(specs), false) => {
                let views = merging.iter().map(|pull| self.origin.files(*pull)).collect();
                let checks = merging.iter().map(|pull| self.origin.checks(*pull)).collect();
                let diffs = merging.iter().map(|pull| self.origin.diff(*pull)).collect();
                let (fetch, folder) = (self.origin.fetch(), specs.clone());
                Judged::Viewing(Boxed::new(Viewing { views, checks, diffs, fetch, reconciles: self, planned, folder }))
            }
            (Some(_), true) | (None, _) => self.advanced(planned),
        }
    }

    fn judging(self, planned: Carrying, barred: &[Barred], specs: &[Spec]) -> Judged<K> {
        let judged: Vec<Judgment> = barred.iter().map(|bars| bars.judged(specs)).collect();
        let refusing = judged.iter().filter_map(|judgment| match judgment {
            Judgment::Refused { pull, .. } => Some(*pull),
            Judgment::Clear | Judgment::Signalled { .. } => None,
        });
        let refused: Vec<PullNumber> = refusing.collect();
        let fresh = judged.into_iter().filter_map(|judgment| match judgment {
            Judgment::Clear => None,
            Judgment::Refused { pull, missed } | Judgment::Signalled { pull, missed } => {
                Some(Raising::new(pull, Cause::Missed(missed)))
            }
        });
        let escalations = self.escalations.missing(fresh.collect());
        Reconciles { escalations, ..self }.advanced(planned.barred(&refused))
    }

    fn advanced(self, planned: Carrying) -> Judged<K> {
        match self.pass {
            Pass::DryRun => Judged::Done(self.ending.ended(Ok(planned))),
            Pass::Whole | Pass::Unmerged => self.carried(planned),
        }
    }

    fn carried(self, planned: Carrying) -> Judged<K> {
        let origin = &self.origin;
        let (cancels, updates, merges) = (planned.cancels(origin), planned.updates(origin), planned.merges(origin));
        let (dispatches, removals) = (planned.dispatches(origin), planned.removals());
        if !(cancels.is_empty() && updates.is_empty() && merges.is_empty()) {
            Judged::Moving(Moving { cancels, updates, merges, reconciles: self, planned })
        } else if !dispatches.is_empty() {
            Judged::Dispatching(Dispatching { dispatches, reconciles: self, planned })
        } else if let Some(patched) = self.escalations.raising(&self.queue, &planned) {
            Judged::Queuing(Boxed::new(patched.take(Queuing { reconciles: self, planned })))
        } else if !removals.is_empty() {
            Judged::Removing(Removing { removals, reconciles: self, planned })
        } else if let Some(main) = planned.install() {
            Judged::Installing(Boxed::new(Queuing { reconciles: self, planned }.take(main)))
        } else {
            Judged::Done(self.ending.ended(Ok(planned)))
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
    lock: Option<Lock>,
    reconciles: Reconciles<K>,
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
    pulls: OpenPulls<Open>,
    #[asks]
    main: Vec<MainHead>,
    #[asks]
    installed: Vec<InstalledHead>,
    #[asks]
    closed: Vec<ClosedPulls<Closed>>,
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
    runs: RecentRuns<Gated>,
    #[asks]
    behind: Vec<Compare>,
    reconciles: Reconciles<K>,
    planned: Carrying,
    open: Vec<Open>,
}

#[derive(Asking, Debug)]
pub struct Viewing<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    views: Vec<PullFiles<Viewed>>,
    #[asks]
    checks: Vec<ChecksList>,
    #[asks]
    diffs: Vec<PullDiff>,
    #[asks]
    fetch: Fetch,
    reconciles: Reconciles<K>,
    planned: Carrying,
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

    fn next(self, read: Self::Answer) -> Located<Telling> {
        let Locating { ground, persistence, .. } = self;
        Reconcile::new(Local::heard(read), Pass::from(persistence), Telling(persistence)).take(ground)
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Queueing<K>
where
    K::Next: Driven,
{
    type Next = Queued<K>;

    fn next(self, read: Self::Answer) -> Queued<K> {
        let Queueing { lock, reconciles, .. } = self;
        match Queue::heard(read) {
            Ok(queue) => Queued::Locking(Boxed::new(Reconciles { queue, ..reconciles }.locking(lock))),
            Err(failure) => Queued::Ended(reconciles.ending.failed(failure)),
        }
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Locking<K>
where
    K::Next: Driven,
{
    type Next = Seized<K>;

    fn next(self, locked: Self::Answer) -> Seized<K> {
        let Locking { lock, observing } = self;
        let Observing { reconciles, .. } = observing;
        match locked {
            None => Seized::Observing(Boxed::new(Observing { reconciles, ..observing })),
            Some(Ok(_held)) => {
                let ending = reconciles.ending.locked(lock.as_ref().map(Lock::unlock));
                let held = Reconciles { ending, ..reconciles };
                Seized::Observing(Boxed::new(Observing { reconciles: held, ..observing }))
            }
            Some(Err(Refusal::Taken)) => Seized::Yielded(reconciles.ending.yielded()),
            Some(Err(refused)) => Seized::Yielded(reconciles.ending.failed(Failure::Unlockable(refused))),
        }
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Observing<K>
where
    K::Next: Driven,
{
    type Next = Judged<K>;

    fn next(self, ObservingAsks { pulls: opened, main, installed, closed, worktrees }: Self::Answer) -> Judged<K> {
        let seen = self.reconciles.seen(main);
        let Ok(open) = opened else { return Judged::Done(seen.ending.ended(Err(Failure::Unobserved))) };
        let built = installed.into_iter().find_map(|read| read.ignoring(Ignored::Unversioned)).map(Versioned::head);
        let install = built.map_or_default(Build::from).install(seen.main);
        let shut = closed.into_iter().filter_map(|read| read.ignoring(Ignored::Unremoved)).flatten();
        let landings: Landings = shut.filter_map(|pull| pull.landed()).collect();
        let tips: Vec<Tip> = open.iter().map(Open::tip).collect();
        let checkouts = worktrees.into_iter().filter_map(|read| read.ignoring(Ignored::Unremoved)).flatten();
        let removals = checkouts
            .filter_map(|checkout| landings.released(&checkout, &tips).map(|pull| Removal::new(pull, checkout)));
        let planned = Carrying::new(install, removals);
        if open.is_empty() {
            seen.judged(planned)
        } else {
            let behind = open.iter().map(|pull| seen.origin.behind(pull.head)).collect();
            let runs = seen.origin.recent();
            Judged::Comparing(Boxed::new(Comparing { runs, behind, reconciles: seen, planned, open }))
        }
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Comparing<K>
where
    K::Next: Driven,
{
    type Next = Judged<K>;

    fn next(self, ComparingAsks { runs: ran, behind: compared }: Self::Answer) -> Judged<K> {
        let Comparing { reconciles, planned, open: opened, .. } = self;
        let Ok(listed) = ran else { return Judged::Done(reconciles.ending.ended(Err(Failure::Unobserved))) };
        let runs: Runs = listed.iter().filter_map(Gated::run).collect();
        let decided = opened.into_iter().zip(compared).map(|(open, behind)| {
            let pull = open.compared(behind);
            let step = reconciles.queue.allowed(open.number, &open.body, runs.step(&pull));
            Decided::new(open, step, runs.superseded(&pull).collect())
        });
        let steps: Vec<Decided> = decided.collect();
        let (merging, queuing) = (reconciles.pass.merging(), reconciles.escalations.queued());
        reconciles.judged(planned.decided(&steps, merging, queuing))
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Viewing<K>
where
    K::Next: Driven,
{
    type Next = Judged<K>;

    fn next(self, ViewingAsks { views: viewed, checks: listed, diffs, fetch: _fetched }: Self::Answer) -> Judged<K> {
        let Viewing { reconciles, planned, folder, .. } = self;
        let merging = planned.merging();
        let diffed: Vec<Diffed> = merging.iter().zip(diffs).map(|(pull, diff)| Diffed::new(*pull, diff)).collect();
        let answered: Vec<_> = merging.iter().zip(viewed.into_iter().zip(listed)).collect();
        let unread: Vec<_> = answered
            .iter()
            .filter(|(_pull, (view, checks))| view.is_err() || checks.is_err())
            .map(|(pull, _answers)| **pull)
            .collect();
        let barred: Vec<_> = answered
            .into_iter()
            .filter_map(|(pull, answers)| match answers {
                (Ok(view), Ok(checks)) => Some(Barred::new(*pull, view, checks)),
                (Err(_unanswered), _) | (_, Err(_unanswered)) => None,
            })
            .collect();
        let specs = Barred::reads(&barred, &folder);
        let held = planned.barred(&unread);
        let measuring = Measuring::new(&barred, diffed, &reconciles.queue, reconciles.main, &reconciles.origin);
        let blames = measuring.blames();
        Judged::Reading(Boxed::new(Reading { specs, blames, reconciles, planned: held, barred, measuring }))
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Reading<K>
where
    K::Next: Driven,
{
    type Next = Judged<K>;

    fn next(self, ReadingAsks { specs: read, blames: blamed }: Self::Answer) -> Judged<K> {
        let Reading { reconciles, planned, barred, measuring, .. } = self;
        let specs = Barred::specs(read);
        let traced = measuring.traced(blamed);
        let logs = traced.logs(&reconciles.origin);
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

    fn next(self, logged: Self::Answer) -> Judged<K> {
        let Logging { traced, reconciles, planned, barred, specs, .. } = self;
        let escalations = reconciles.escalations.churning(traced.churned(logged));
        Reconciles { escalations, ..reconciles }.judging(planned, &barred, &specs)
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Moving<K>
where
    K::Next: Driven,
{
    type Next = Judged<K>;

    fn next(self, MovingAsks { cancels: cancelled, updates: updated, merges: merged }: Self::Answer) -> Judged<K> {
        let Moving { reconciles, planned, .. } = self;
        reconciles.advanced(planned.heard(Heard::Moved { cancelled, updated, merged }))
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Dispatching<K>
where
    K::Next: Driven,
{
    type Next = Judged<K>;

    fn next(self, dispatched: Self::Answer) -> Judged<K> {
        let Dispatching { reconciles, planned, .. } = self;
        reconciles.advanced(planned.heard(Heard::Dispatched(dispatched)))
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Removing<K>
where
    K::Next: Driven,
{
    type Next = Deleting<K>;

    fn next(self, removed: Self::Answer) -> Deleting<K> {
        let Removing { reconciles, planned, .. } = self;
        let deletions = planned.deletions(&reconciles.origin, &removed);
        Deleting { deletions, reconciles, planned, removed }
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Deleting<K>
where
    K::Next: Driven,
{
    type Next = Judged<K>;

    fn next(self, deleted: Self::Answer) -> Judged<K> {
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
        Ended::new(reconciled.map(|done| {
            let refused = done.completed().is_err() || done.installed().is_err();
            let ended = match (persistence, refused) {
                (Persistence::File, true) => Err(Failure::Unemitted),
                (Persistence::File, false) | (Persistence::DryRun, true | false) => Ok(Outcome::Reconciled),
            };
            Uttered::new(done.shown(), ended)
        }))
    }
}
