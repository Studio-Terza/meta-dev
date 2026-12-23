mod installing;
mod state;

use std::collections::BTreeSet;
use std::convert::Infallible;

use design_ports::{InstalledHead, Unversioned, Versioned};
use dispatch_ports::{Ran, Unanswered};
use file_ports::{Location, Text};
use gh_ports::{
    BranchUpdate, Check, ChecksList, Closed, ClosedPulls, Compare, Compared, Found, Mergeability, MutantsDispatch,
    Open, OpenPulls, PullDiff, PullFiles, PullMerge, PullNumber, RecentRuns, Reference, RemoteHead, RunCancel,
    Standing, Viewed, Workflowed,
};
use git_ports::{Blame, Branch, BranchDelete, Fetch, Log, Logged, WorktreeList, WorktreeRemove};
use grammar::git::{Blames, Hunks, Worktree, Worktrees};
use invariants::Ignoring;
use json_ports::JsonFailure;
use machine::{Answerer, Boxed, Driven, Edge, Ended, Lock, Played, Read, Refusal, Tape, Unlock, Written};
use machine_derive::{Driven, Edge, State};
use reconcile::{Checkout, Landed, Mergeable, Observed, Pull, Raised, Run};
use timer_ports::Wall;

use super::super::Ground;
use super::super::persistence::Persistence;
use super::emit::{Applied, Applying, Emitted as Emission, Patched};
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{
    Barred, Diffed, Given, InstallStep, Judgment, Kept, Local, Measuring, Misses, Origin, Place, Queue, Spec, Traced,
};
use crate::cli::uttered::Uttered;
pub use installing::Begun as Installing;
use state::{Carrying, Heads, Heard, Installed, Unlocking};
pub use state::{Escalations, Ledger, Merges, Reconciled, Reconciles, Seat, Site, Unmade};

#[derive(Debug)]
pub struct Reconciling;

#[derive(Edge, Debug)]
#[edge(on = Result<Reconciled, Failure>, to = Ended<Result<Uttered, Failure>>, by = Telling::told)]
struct Telling(Persistence);

#[derive(Debug)]
struct Seen {
    installed: Vec<Result<Versioned, Unanswered<Unversioned>>>,
    closed: Vec<Result<Vec<Closed>, Unanswered<JsonFailure>>>,
    worktrees: Vec<Result<Worktrees, Unanswered<Infallible>>>,
}

#[derive(Driven, Debug)]
pub enum Located<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    Ended(K::Next),
    Queueing(Boxed<Queueing<K>>),
    Locking(Boxed<Locking<K>>),
}

#[derive(Driven, Debug)]
pub enum Queued<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    Ended(K::Next),
    Locking(Boxed<Locking<K>>),
}

#[derive(Driven, Debug)]
pub enum Seized<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    Yielded(K::Next),
    Observing(Boxed<Observing<K>>),
}

#[derive(Driven, Debug)]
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
        let standing = compared.ignoring(Ignored::Uncompared).map(|read| read.standing());
        open.made(|_number, _head, _branch, mergeable| match (mergeable, standing) {
            (Mergeability::Conflicting, _standing) => Mergeable::Conflicting,
            (Mergeability::Clean | Mergeability::Unknown, Some(Standing::Behind)) => Mergeable::Behind,
            (Mergeability::Clean | Mergeability::Unknown, Some(Standing::Level) | None) => Mergeable::Clean,
        })
    }

    fn run(listed: &Workflowed, now: Wall) -> Option<Run> {
        listed.made(|id, headed, head, workflow, attempt, updated, status| {
            let branch = headed.as_ref().parse::<Branch>().ignoring(Ignored::Unbranched)?;
            let since = now.since(updated);
            Some(Run { id, branch, head, workflow, attempt, status, since })
        })
    }

    fn landed(closed: &Closed, now: Wall) -> Option<Landed> {
        closed.made(|number, headed, head, merged| {
            let branch = headed.as_ref().parse::<Branch>().ignoring(Ignored::Unbranched)?;
            Some(Landed { number, branch, head, merged: merged.map(|at| now.since(at)) })
        })
    }

    fn checkouts(worktrees: &Worktrees) -> Vec<Checkout> {
        let checkout = |listed: &Worktree| -> Option<Checkout> {
            listed.made(|path, sha, branch| {
                let head = sha?.as_ref().parse().ignoring(Ignored::Unheaded)?;
                Some(Checkout { path: path.clone(), branch: Branch::from(branch?.clone()), head })
            })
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
        let seated = local.origin(|given| ground.resolved(given));
        let configured = seated.map(|origin| ground.made(|now| Seat { origin, now, lock }));
        let queued = local.queue.map(|file| ground.resolved(&file));
        let installs = Reconciling::taken(ground);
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

    pub fn taken(ground: &Ground) -> Site {
        Site { scratch: ground.kept(Kept::Agents), workspace: ground.workspace() }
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
        installs: Site,
        escalations: Escalations,
        then: K,
    ) -> Locking<K> {
        let Seat { origin, now, lock: place } = seat;
        let lock = (persistence == Persistence::File).then(|| Lock(place.file()));
        let repository = origin.repository.clone();
        let directory = origin.checkout.at(|at| at);
        let (main, installed, landed, worktrees) = (
            vec![RemoteHead {
                reference: Reference::Main,
                repository: repository.clone(),
                directory: directory.clone(),
            }],
            vec![InstalledHead { directory: installs.workspace.at(|at| at) }],
            vec![ClosedPulls { repository: repository.clone(), directory: directory.clone() }],
            vec![WorktreeList { directory: directory.clone() }],
        );
        let heads = Heads::default();
        let (missed, churned) = (Vec::new(), Vec::new());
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
            installed: Ok(Installed),
            missed,
            churned,
            then,
        };
        let pulls = OpenPulls { repository, directory };
        Locking { lock, observing: Observing { pulls, main, installed, closed: landed, worktrees, reconciles } }
    }

    fn seen(self, main: Vec<Result<Found, Unanswered<JsonFailure>>>, seen: Seen) -> Self {
        let observed = main.iter().all(Result::is_ok).then_some(Installed);
        let Seen { installed, closed: read_closed, worktrees: read_worktrees } = seen;
        let closed = read_closed.into_iter().filter_map(|read| read.ignoring(Ignored::Unremoved)).flatten();
        let worktrees = read_worktrees.into_iter().filter_map(|read| read.ignoring(Ignored::Unremoved));
        let heads = Heads {
            main: main.into_iter().find_map(|read| match read {
                Ok(found) => found.head(),
                Err(_unread) => None,
            }),
            installed: installed.into_iter().find_map(|read| read.ignoring(Ignored::Unversioned)),
            landed: closed.filter_map(|landed| Reconciling::landed(&landed, self.now)).collect(),
            checkouts: worktrees.flat_map(|listing| Reconciling::checkouts(&listing)).collect(),
        };
        Reconciles { heads, installed: observed.ok_or_else(|| Unmade::from(InstallStep::Observe)), ..self }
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
                let viewed = |at: Location| {
                    let views = merging
                        .iter()
                        .map(|pull| PullFiles { pull: *pull, repository: repository.clone(), directory: at.clone() })
                        .collect();
                    let checks = merging
                        .iter()
                        .map(|pull| ChecksList { pull: *pull, repository: repository.clone(), directory: at.clone() })
                        .collect();
                    let diffs = merging
                        .iter()
                        .map(|pull| PullDiff { pull: *pull, repository: repository.clone(), directory: at.clone() })
                        .collect();
                    (views, checks, diffs, Fetch { directory: at })
                };
                let (views, checks, diffs, fetch) = checkout.at(viewed);
                let folder = specs.clone();
                let viewing = Viewing { views, checks, diffs, fetch, reconciles: self, planned, merging, folder };
                Judged::Viewing(Boxed::new(viewing))
            }
            (Merges::Taken { .. } | Merges::Withheld, _) => self.advanced(planned),
        }
    }

    fn judging(self, planned: Carrying, barred: &[Barred], specs: &[Spec]) -> Judged<K> {
        let judged: Vec<(PullNumber, Judgment)> =
            barred.iter().map(|bars| bars.made(|pull| (pull, bars.judged(specs)))).collect();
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
        let asked = |at: Location| {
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
            (cancels, updates, merges, dispatches)
        };
        let (cancels, updates, merges, dispatches) = checkout.at(asked);
        let raised: Vec<Raised> = planned.escalations().filter(|_raised| carrying).cloned().collect();
        let (removals, branches): (Vec<WorktreeRemove>, Vec<Branch>) = planned
            .removals()
            .filter(|_removal| carrying)
            .map(|removal| (WorktreeRemove::Here { directory: removal.checkout.clone() }, removal.branch.clone()))
            .unzip();
        let install = planned.install().filter(|_main| carrying).map(|main| (main, self.installs.clone()));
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
    installs: Site,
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
#[state(Next = Judged<K>, by = Reconciling::observing)]
pub struct Observing<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    pulls: OpenPulls,
    #[asks]
    main: Vec<RemoteHead>,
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
            None => Seized::Observing(Boxed::new(observing)),
            Some(Ok(_held)) => {
                let reconciles = Reconciles { unlock: lock.map(|Lock(file)| Unlock(file)), ..observing.reconciles };
                Seized::Observing(Boxed::new(Observing { reconciles, ..observing }))
            }
            Some(Err(Refusal::Taken)) => Seized::Yielded(observing.reconciles.yielded()),
            Some(Err(refused)) => Seized::Yielded(observing.reconciles.then.take(Err(Failure::Unlockable(refused)))),
        }
    }

    pub fn observing<K: Edge<Result<Reconciled, Failure>>>(
        state: Observing<K>,
        opened: Result<Vec<Open>, Unanswered<JsonFailure>>,
        main: Vec<Result<Found, Unanswered<JsonFailure>>>,
        installed: Vec<Result<Versioned, Unanswered<Unversioned>>>,
        closed: Vec<Result<Vec<Closed>, Unanswered<JsonFailure>>>,
        worktrees: Vec<Result<Worktrees, Unanswered<Infallible>>>,
    ) -> Judged<K>
    where
        K::Next: Driven,
    {
        let seen = state.reconciles.seen(main, Seen { installed, closed, worktrees });
        match opened {
            Ok(open) if open.is_empty() => seen.judged(Vec::new(), Vec::new(), Vec::new()),
            Ok(open) => {
                let Origin { checkout, repository } = seen.origin.clone();
                let asked = |directory: Location| {
                    let behind = open
                        .iter()
                        .map(|pull| {
                            pull.made(|_number, head, _branch, _mergeable| Compare::Behind {
                                head,
                                repository: repository.clone(),
                                directory: directory.clone(),
                            })
                        })
                        .collect();
                    (behind, RecentRuns { repository, directory })
                };
                let (behind, runs) = checkout.at(asked);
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
        let pulls = open.iter().zip(compared).map(|(pull, behind)| {
            let merge = Reconciling::mergeable(pull, behind);
            pull.made(|number, head, branch, _mergeable| Pull { number, branch: branch.clone(), head, merge })
        });
        let held = open.iter().filter_map(|pull| reconciles.queue.holding(pull)).collect();
        let runs = listed.iter().filter_map(|run| Reconciling::run(run, reconciles.now)).collect();
        reconciles.judged(pulls.collect(), runs, held)
    }

    pub fn viewing<K: Edge<Result<Reconciled, Failure>>>(
        state: Viewing<K>,
        viewed: Vec<Result<Viewed, Unanswered<JsonFailure>>>,
        listed: Vec<Result<Vec<Check>, Unanswered<JsonFailure>>>,
        diffs: Vec<Result<Hunks, Unanswered<Infallible>>>,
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
        let main = reconciles.heads.main;
        let measuring =
            reconciles.origin.checkout.at(|at| Measuring::new(&barred, diffed, &reconciles.queue, main, &at));
        let blames = measuring.blames();
        Judged::Reading(Boxed::new(Reading { specs, blames, reconciles, planned: held, barred, measuring }))
    }

    pub fn reading<K: Edge<Result<Reconciled, Failure>>>(
        state: Reading<K>,
        read: Vec<Result<Text, Refusal>>,
        blamed: Vec<Result<Blames, Unanswered<Infallible>>>,
    ) -> Judged<K>
    where
        K::Next: Driven,
    {
        let Reading { reconciles, planned, barred, measuring, .. } = state;
        let specs = Barred::specs(read);
        let traced = measuring.traced(blamed);
        let logs = reconciles.origin.checkout.at(|at| traced.logs(&at));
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
        let deleted = |directory: Location| {
            gone.map(|(branch, _ran)| BranchDelete { branch, directory: directory.clone() }).collect()
        };
        let deletions = reconciles.origin.checkout.at(deleted);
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
            let refused = done.completed().is_err() || done.installed.is_err();
            let ended = match (persistence, refused) {
                (Persistence::File, true) => Err(Failure::Unemitted),
                (Persistence::File, false) | (Persistence::DryRun, true | false) => Ok(Outcome::Reconciled),
            };
            Uttered::new(done.shown(), ended)
        }))
    }
}
