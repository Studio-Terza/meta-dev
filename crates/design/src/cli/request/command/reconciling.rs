mod installing;
mod state;
mod tending;

use std::collections::BTreeSet;
use std::convert::Infallible;

use claude_ports::running::Matching;
use design_ports::{InstalledHead, Unversioned, Versioned};
use dispatch_ports::{Ran, Unanswered};
use file_ports::{Location, Text};
use gh_ports::{
    BranchUpdate, Check, ChecksList, Closed, ClosedPulls, Compare, Compared, Diff, Found, MainHead, Mergeability,
    MutantsDispatch, Open, OpenPulls, PullDiff, PullFiles, PullMerge, PullNumber, RecentRuns, RunCancel, Viewed,
    Workflowed,
};
use git_ports::{Blame, Blamed, Branch, BranchDelete, Fetch, Listing, Log, Logged, WorktreeList, WorktreeRemove};
use grammar::git::Worktree;
use invariants::Ignoring;
use json_ports::JsonFailure;
use machine::{
    Answerer, Boxed, Driven, Edge, Ended, File, List, Lock, Played, Read, Refusal, Tail, Tailed, Tape, Unlock, Written,
};
use machine_derive::{Edge, Next, State};
use newtype::Wrapping;
use reconcile::{Attempt, Checkout, Landed, Mergeable, Observed, Pull, Queued as Waiting, Raised, Run, Session};
use timer_ports::Wall;

use super::super::Ground;
use super::super::persistence::Persistence;
use super::emit::{Applied, Applying, Emitted as Emission, Patched};
use super::harness::{Harness, Output};
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{
    Barred, Diffed, Given, InstallStep, Judgment, Kept, Local, Measuring, Misses, Origin, Place, Queue, Spec, Traced,
};
use crate::cli::uttered::Uttered;
pub use installing::Begun as Installing;
pub use state::{
    Attempted, Escalations, Followed, Installs, Ledger, Merges, Reconciled, Reconciles, Seat, Site, Unmade,
};
use state::{Carrying, Heads, Heard, Unlocking};
use tending::{Surveying, Tended, Tends, Work};

#[derive(Debug)]
pub struct Reconciling;

#[derive(Edge, Debug)]
#[edge(on = Result<Reconciled, Failure>, to = Ended<Result<Uttered, Failure>>, by = Telling::told)]
struct Telling(Persistence);

#[derive(Debug)]
struct Seen {
    installed: Vec<Result<Versioned, Unanswered<Unversioned>>>,
    closed: Vec<Result<Vec<Closed>, Unanswered<JsonFailure>>>,
    worktrees: Vec<Result<Listing, Unanswered<Infallible>>>,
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
    Watching(Boxed<Watching<K>>),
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
    Restarting(Boxed<Surveying<Restarted<K>>>),
}

#[derive(Edge, Debug)]
#[edge(on = Tended, to = Judged<K>, by = Restarted::restarted)]
pub struct Restarted<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    reconciles: Reconciles<K>,
    planned: Carrying,
}

impl<K: Edge<Result<Reconciled, Failure>>> Restarted<K>
where
    K::Next: Driven,
{
    fn restarted(self, tended: Tended) -> Judged<K> {
        let Restarted { reconciles, planned } = self;
        reconciles.advanced(planned.restarted(tended))
    }
}

#[derive(Edge, Debug)]
#[edge(on = Applied, to = Judged<K>, by = Queuing::queued)]
pub struct Queuing<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    reconciles: Reconciles<K>,
    planned: Carrying,
}

impl<K: Edge<Result<Reconciled, Failure>>> Queuing<K>
where
    K::Next: Driven,
{
    fn queued(self, applied: Applied) -> Judged<K> {
        let Queuing { reconciles, planned } = self;
        Reconciles { missed: Vec::new(), churned: Vec::new(), ..reconciles }.advanced(planned.queued(applied))
    }
}

impl Reconciling {
    pub fn planned<A: Answerer>(
        ground: &Ground,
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

    fn checkouts(listing: &Listing) -> Vec<Checkout> {
        let worktrees = listing.worktrees();
        let checkout = |listed: &Worktree<'_>| -> Option<Checkout> {
            let head = listed.head()?.parse().ignoring(Ignored::Unheaded)?;
            Some(Checkout { path: Location::from(listed.path()), branch: Branch::from(listed.branch()?), head })
        };
        worktrees.listed().iter().filter_map(checkout).collect()
    }

    pub fn located<K: Edge<Result<Reconciled, Failure>>>(
        ground: &Ground,
        local: Local,
        persistence: Persistence,
        merges: Merges,
        then: K,
    ) -> Located<K>
    where
        K::Next: Driven,
    {
        let lock = ground.kept(Kept::Reconcile);
        let configured =
            local.origin(|given| ground.resolved(given)).map(|origin| Seat { origin, now: ground.now(), lock });
        let queued = local.queue.map(|file| ground.resolved(&file));
        let work = local.work.map(|worker| Work {
            session: worker.session,
            transcript: ground.resolved(&worker.transcript),
            brief: ground.resolved(&worker.brief),
            harness: ground.harness().cloned(),
        });
        let installs = Reconciling::taken(ground, work);
        match (configured, queued) {
            (Some(seat), Some(file)) => {
                let queue = Read(file.file());
                let ledger = Ledger { file, from: ground.rendered(&seat.origin.checkout) };
                Located::Queueing(Boxed::new(Queueing { queue, seat, persistence, merges, installs, ledger, then }))
            }
            (Some(seat), None) => {
                let (queue, withheld) = (Queue::default(), Escalations::Withheld);
                let begun = Reconciles::begun(seat, queue, persistence, merges, installs, withheld, then);
                Located::Locking(Boxed::new(begun))
            }
            (None, _queue) => Located::Ended(then.take(Err(Failure::Uncheckedout))),
        }
    }

    pub fn taken(ground: &Ground, work: Option<Work>) -> Installs {
        Installs::Taken(Site { scratch: ground.kept(Kept::Agents), workspace: ground.workspace().clone(), work })
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> Reconciles<K>
where
    K::Next: Driven,
{
    pub fn begun(
        seat: Seat,
        queue: Queue,
        persistence: Persistence,
        merges: Merges,
        installs: Installs,
        escalations: Escalations,
        then: K,
    ) -> Locking<K> {
        let Seat { origin, now, lock: place } = seat;
        let lock = (persistence == Persistence::File).then(|| Lock(place.file()));
        let directory = origin.checkout.inner().clone();
        let repository = origin.repository.clone();
        let (main, installed, landed, worktrees) = match &installs {
            Installs::Withheld => (Vec::new(), Vec::new(), Vec::new(), Vec::new()),
            Installs::Taken(site) => (
                vec![MainHead { repository: repository.clone(), directory: directory.clone() }],
                vec![InstalledHead { directory: site.workspace.inner().clone() }],
                vec![ClosedPulls { repository: repository.clone(), directory: directory.clone() }],
                vec![WorktreeList { directory: directory.clone() }],
            ),
        };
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

    fn watched(observing: Observing<K>) -> Watching<K> {
        let work = match &observing.reconciles.installs {
            Installs::Taken(Site { work: Some(work), workspace, .. }) => {
                Some(((work.matching(workspace), work.tail()), work.folders()))
            }
            Installs::Taken(Site { work: None, .. }) | Installs::Withheld => None,
        };
        let (watched, listed): (Vec<_>, Vec<Vec<List>>) = work.into_iter().unzip();
        let (matching, transcript) = watched.into_iter().unzip();
        Watching { matching, transcript, folders: listed.into_iter().flatten().collect(), observing }
    }

    fn seen(self, main: Vec<Result<Found, Unanswered<JsonFailure>>>, seen: Seen) -> Self {
        let unread = main.iter().any(Result::is_err).then(|| Unmade::from(InstallStep::Observe));
        let Seen { installed, closed: read_closed, worktrees: read_worktrees } = seen;
        let work = self.heads.work.clone();
        let closed = read_closed.into_iter().filter_map(|read| read.ignoring(Ignored::Unremoved)).flatten();
        let worktrees = read_worktrees.into_iter().filter_map(|read| read.ignoring(Ignored::Unremoved));
        let heads = Heads {
            main: main.into_iter().find_map(|read| match read {
                Ok(found) => found.head(),
                Err(_unread) => None,
            }),
            installed: installed.into_iter().find_map(|read| read.ignoring(Ignored::Unversioned)).map(Versioned::head),
            landed: closed.filter_map(|landed| Reconciling::landed(&landed, self.now)).collect(),
            checkouts: worktrees.flat_map(|listing| Reconciling::checkouts(&listing)).collect(),
            work,
        };
        Reconciles { heads, unmade: unread, ..self }
    }

    fn judged(self, pulls: Vec<Pull>, runs: Vec<Run>, held: Vec<PullNumber>) -> Judged<K> {
        let Heads { main, installed, landed, checkouts, work } = self.heads.clone();
        let escalated = self.queue.raised();
        let unblocked = self.queue.unblocked();
        let queued = unblocked.as_ref().map_or(Waiting::Empty, |_item| Waiting::Waiting);
        let observed = Observed { pulls, runs, escalated, held, main, installed, landed, checkouts, work, queued };
        let state = tending::State::observed(&observed, unblocked);
        let planned = Carrying::new(observed.reconciled(), state, &self.merges, &self.installs, &self.escalations);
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
        let install = match &self.installs {
            Installs::Taken(site) => planned.install().filter(|_main| carrying).map(|main| (main, site.clone())),
            Installs::Withheld => None,
        };
        let restart = match &self.installs {
            Installs::Taken(Site { work: Some(work), workspace, .. }) => planned
                .restart()
                .filter(|_restart| carrying)
                .map(|restarting| (work.clone(), workspace.clone(), restarting.clone())),
            Installs::Taken(Site { work: None, .. }) | Installs::Withheld => None,
        };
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
            let queuing = Queuing { reconciles: self, planned };
            Judged::Queuing(Boxed::new(Emission::patched(Some(patched), Vec::new(), queuing)))
        } else if !removals.is_empty() {
            Judged::Removing(Removing { removals, reconciles: self, planned, branches })
        } else if let Some((work, workspace, restarting)) = restart {
            let then = Restarted { reconciles: self, planned };
            Judged::Restarting(Boxed::new(Tends::begun(work, &workspace, restarting, then)))
        } else if let Some((main, site)) = install {
            Judged::Installing(Boxed::new(Installing::started(self, planned, main, site)))
        } else {
            Judged::Done(self.ended(Ok(planned)))
        }
    }
}

#[derive(State, Debug)]
#[state(Next = Located<Telling>, by = Reconciling::locating)]
struct Locating<'ground> {
    #[asks]
    local: Read,
    ground: &'ground Ground,
    persistence: Persistence,
}

#[derive(State, Debug)]
#[state(Next = Queued<K>, by = Reconciling::queueing)]
pub struct Queueing<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    queue: Read,
    seat: Seat,
    persistence: Persistence,
    merges: Merges,
    installs: Installs,
    ledger: Ledger,
    then: K,
}

#[derive(State, Debug)]
#[state(Next = Seized<K>, by = Reconciling::locking)]
pub struct Locking<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    lock: Option<Lock>,
    observing: Observing<K>,
}

#[derive(State, Debug)]
#[state(Next = Tailing<K>, by = Reconciling::watching)]
pub struct Watching<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    matching: Vec<Matching>,
    #[asks]
    transcript: Vec<Tail>,
    #[asks]
    folders: Vec<List>,
    observing: Observing<K>,
}

#[derive(State, Debug)]
#[state(Next = Observing<K>, by = Reconciling::tailing)]
pub struct Tailing<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    tails: Vec<Tail>,
    outputs: Vec<Output>,
    session: Option<Session>,
    observing: Observing<K>,
}

#[derive(State, Debug)]
#[state(Next = Judged<K>, by = Reconciling::observing)]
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

#[derive(State, Debug)]
#[state(Next = Judged<K>, by = Reconciling::comparing)]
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

#[derive(State, Debug)]
#[state(Next = Judged<K>, by = Reconciling::viewing)]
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

#[derive(State, Debug)]
#[state(Next = Judged<K>, by = Reconciling::reading)]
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

#[derive(State, Debug)]
#[state(Next = Judged<K>, by = Reconciling::logging)]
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

#[derive(State, Debug)]
#[state(Next = Judged<K>, by = Reconciling::moving)]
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

#[derive(State, Debug)]
#[state(Next = Judged<K>, by = Reconciling::dispatching)]
pub struct Dispatching<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    dispatches: Vec<MutantsDispatch>,
    reconciles: Reconciles<K>,
    planned: Carrying,
}

#[derive(State, Debug)]
#[state(Next = Deleting<K>, by = Reconciling::removing)]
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

#[derive(State, Debug)]
#[state(Next = Judged<K>, by = Reconciling::deleting)]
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

impl Reconciling {
    fn locating(Locating { ground, persistence, .. }: Locating<'_>, read: Result<Text, Refusal>) -> Located<Telling> {
        let local = Local::heard(read);
        let merges = Merges::Taken { specs: local.specs.as_ref().map(|folder| ground.resolved(folder)) };
        Reconciling::located(ground, local, persistence, merges, Telling(persistence))
    }

    pub fn queueing<K: Edge<Result<Reconciled, Failure>>>(state: Queueing<K>, read: Result<Text, Refusal>) -> Queued<K>
    where
        K::Next: Driven,
    {
        let Queueing { seat, persistence, merges, installs, ledger, then, .. } = state;
        match Queue::heard(read) {
            Ok(queue) => {
                let escalations = Escalations::Taken(ledger);
                let begun = Reconciles::begun(seat, queue, persistence, merges, installs, escalations, then);
                Queued::Locking(Boxed::new(begun))
            }
            Err(failure) => Queued::Ended(then.take(Err(failure))),
        }
    }

    pub fn locking<K: Edge<Result<Reconciled, Failure>>>(
        state: Locking<K>,
        locked: Option<Result<Written, Refusal>>,
    ) -> Seized<K>
    where
        K::Next: Driven,
    {
        let Locking { lock, observing } = state;
        match locked {
            None => Seized::Watching(Boxed::new(Reconciles::watched(observing))),
            Some(Ok(_held)) => {
                let reconciles = Reconciles { unlock: lock.map(|Lock(file)| Unlock(file)), ..observing.reconciles };
                Seized::Watching(Boxed::new(Reconciles::watched(Observing { reconciles, ..observing })))
            }
            Some(Err(Refusal::Taken)) => Seized::Yielded(observing.reconciles.yielded()),
            Some(Err(refused)) => Seized::Yielded(observing.reconciles.then.take(Err(Failure::Unlockable(refused)))),
        }
    }

    pub fn watching<K: Edge<Result<Reconciled, Failure>>>(
        state: Watching<K>,
        matched: Vec<Option<Ran>>,
        tailed: Vec<Result<Tailed, Refusal>>,
        listed: Vec<Result<Vec<File>, Refusal>>,
    ) -> Tailing<K>
    where
        K::Next: Driven,
    {
        let outputs = Harness::outputs(listed);
        let tails = outputs.iter().map(Output::tail).collect();
        let session = Work::seen(matched, tailed);
        Tailing { tails, outputs, session, observing: state.observing }
    }

    pub fn tailing<K: Edge<Result<Reconciled, Failure>>>(
        state: Tailing<K>,
        tailed: Vec<Result<Tailed, Refusal>>,
    ) -> Observing<K>
    where
        K::Next: Driven,
    {
        let Tailing { outputs, session, observing, .. } = state;
        let heads = Heads { work: Work::worked(session, outputs, tailed), ..Heads::default() };
        Observing { reconciles: Reconciles { heads, ..observing.reconciles }, ..observing }
    }

    pub fn observing<K: Edge<Result<Reconciled, Failure>>>(
        state: Observing<K>,
        opened: Result<Vec<Open>, Unanswered<JsonFailure>>,
        main: Vec<Result<Found, Unanswered<JsonFailure>>>,
        installed: Vec<Result<Versioned, Unanswered<Unversioned>>>,
        closed: Vec<Result<Vec<Closed>, Unanswered<JsonFailure>>>,
        worktrees: Vec<Result<Listing, Unanswered<Infallible>>>,
    ) -> Judged<K>
    where
        K::Next: Driven,
    {
        let seen = state.reconciles.seen(main, Seen { installed, closed, worktrees });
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

    pub fn comparing<K: Edge<Result<Reconciled, Failure>>>(
        state: Comparing<K>,
        ran: Result<Vec<Workflowed>, Unanswered<JsonFailure>>,
        compared: Vec<Result<Compared, Unanswered<JsonFailure>>>,
    ) -> Judged<K>
    where
        K::Next: Driven,
    {
        let Comparing { reconciles, open, .. } = state;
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

    pub fn viewing<K: Edge<Result<Reconciled, Failure>>>(
        state: Viewing<K>,
        viewed: Vec<Result<Viewed, Unanswered<JsonFailure>>>,
        listed: Vec<Result<Vec<Check>, Unanswered<JsonFailure>>>,
        diffs: Vec<Result<Diff, Unanswered<Infallible>>>,
        _fetched: Option<Ran>,
    ) -> Judged<K>
    where
        K::Next: Driven,
    {
        let Viewing { reconciles, planned, merging, folder, .. } = state;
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

    pub fn reading<K: Edge<Result<Reconciled, Failure>>>(
        state: Reading<K>,
        read: Vec<Result<Text, Refusal>>,
        blamed: Vec<Result<Blamed, Unanswered<Infallible>>>,
    ) -> Judged<K>
    where
        K::Next: Driven,
    {
        let Reading { reconciles, planned, barred, measuring, .. } = state;
        let specs = Barred::specs(read);
        let traced = measuring.traced(blamed);
        let logs = traced.logs(reconciles.origin.checkout.inner());
        if logs.is_empty() {
            reconciles.judging(planned, &barred, &specs)
        } else {
            Judged::Logging(Boxed::new(Logging { logs, traced, reconciles, planned, barred, specs }))
        }
    }

    pub fn logging<K: Edge<Result<Reconciled, Failure>>>(
        state: Logging<K>,
        logged: Vec<Result<Logged, Unanswered<Infallible>>>,
    ) -> Judged<K>
    where
        K::Next: Driven,
    {
        let Logging { logs, traced, reconciles, planned, barred, specs } = state;
        let fresh = traced.churned(&logs, logged);
        let churned = reconciles.churned.iter().cloned().chain(fresh).collect();
        Reconciles { churned, ..reconciles }.judging(planned, &barred, &specs)
    }

    pub fn moving<K: Edge<Result<Reconciled, Failure>>>(
        state: Moving<K>,
        cancelled: Vec<Option<Ran>>,
        updated: Vec<Option<Ran>>,
        merged: Vec<Option<Ran>>,
    ) -> Judged<K>
    where
        K::Next: Driven,
    {
        let Moving { reconciles, planned, .. } = state;
        reconciles.advanced(planned.heard(Heard::Moved { cancelled, updated, merged }))
    }

    pub fn dispatching<K: Edge<Result<Reconciled, Failure>>>(
        state: Dispatching<K>,
        dispatched: Vec<Option<Ran>>,
    ) -> Judged<K>
    where
        K::Next: Driven,
    {
        let Dispatching { reconciles, planned, .. } = state;
        reconciles.advanced(planned.heard(Heard::Dispatched(dispatched)))
    }

    pub fn removing<K: Edge<Result<Reconciled, Failure>>>(state: Removing<K>, removed: Vec<Option<Ran>>) -> Deleting<K>
    where
        K::Next: Driven,
    {
        let Removing { reconciles, planned, branches, .. } = state;
        let gone =
            branches.into_iter().zip(&removed).filter(|(_branch, ran)| ran.as_ref().and_then(Ran::succeeded).is_some());
        let directory = reconciles.origin.checkout.inner().clone();
        let deletions = gone.map(|(branch, _ran)| BranchDelete { branch, directory: directory.clone() }).collect();
        Deleting { deletions, reconciles, planned, removed }
    }

    pub fn deleting<K: Edge<Result<Reconciled, Failure>>>(state: Deleting<K>, deleted: Vec<Option<Ran>>) -> Judged<K>
    where
        K::Next: Driven,
    {
        let Deleting { reconciles, planned, removed, .. } = state;
        let released = removed
            .into_iter()
            .scan(deleted.into_iter(), |deletions, ran| {
                Some(ran.filter(|worktree| worktree.succeeded().is_some()).and_then(|_gone| deletions.next().flatten()))
            })
            .collect();
        reconciles.advanced(planned.heard(Heard::Removed(released)))
    }
}

impl Telling {
    fn told(self, reconciled: Result<Reconciled, Failure>) -> Ended<Result<Uttered, Failure>> {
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
