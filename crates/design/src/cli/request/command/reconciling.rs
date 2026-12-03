mod installing;
mod state;

use std::collections::BTreeSet;
use std::convert::Infallible;

use design_ports::{InstalledHead, Unversioned, Versioned};
use dispatch_ports::{Ran, Unanswered};
use file_ports::{Location, Text};
use gh_ports::{
    BranchUpdate, Check, ChecksList, Closed, ClosedPulls, CommitSha, Compare, Compared, Found, MainHead, Mergeability,
    MutantsDispatch, Open, OpenPulls, PullFiles, PullMerge, PullNumber, RecentRuns, RunCancel, Viewed, Workflowed,
};
use git_ports::{Branch, BranchDelete, Listing, WorktreeList, WorktreeRemove};
use grammar::git::Worktree;
use invariants::Ignoring;
use json_ports::JsonFailure;
use machine::{Answerer, Boxed, Driven, Edge, Ended, Next, Played, Read, Refusal, Tape, steps};
use newtype::Wrapping;
use reconcile::{Action, Attempt, Checkout, Kind, Landed, Mergeable, Observed, Pull, Raised, Run};

use super::super::Ground;
use super::super::persistence::Persistence;
use super::emit::{Applied, Applying, Emitted as Emission, Patched};
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Barred, Given, InstallStep, Judgment, Kept, Local, Misses, Place, Queue, Spec};
use crate::cli::uttered::Uttered;
pub use installing::Begun as Installing;
use state::{Carried, Emitted, Heads};
pub use state::{Escalations, Followed, Installs, Ledger, Merges, Reconciled, Reconciles, Site, Unmade};

#[derive(Debug)]
pub struct Reconciling;

#[derive(Edge, Debug)]
#[edge(on = Result<Reconciled, Failure>, to = Ended<Result<Uttered, Failure>>, by = Telling::told)]
struct Telling(Persistence);

#[derive(Debug, Default)]
struct Batches {
    cancels: Vec<RunCancel>,
    updates: Vec<BranchUpdate>,
    merges: Vec<PullMerge>,
    dispatches: Vec<MutantsDispatch>,
    raised: Vec<Raised>,
    built: Option<CommitSha>,
    removals: Vec<WorktreeRemove>,
    branches: Vec<Branch>,
}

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
    Queueing(Queueing<K>),
    Observing(Boxed<Observing<K>>),
}

#[derive(Next, Debug)]
pub enum Queued<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    Ended(K::Next),
    Observing(Boxed<Observing<K>>),
}

#[derive(Next, Debug)]
pub enum Judged<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    Done(K::Next),
    Comparing(Boxed<Comparing<K>>),
    Viewing(Boxed<Viewing<K>>),
    Reading(Boxed<Reading<K>>),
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
    planned: Vec<Emitted>,
}

impl<K: Edge<Result<Reconciled, Failure>>> Queuing<K>
where
    K::Next: Driven,
{
    fn queued(self, applied: Applied) -> Judged<K> {
        let Queuing { reconciles, planned } = self;
        Reconciles { missed: Vec::new(), ..reconciles }.advanced(Emitted::queued(planned, applied))
    }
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

    fn landed(closed: &Closed) -> Option<Landed> {
        let branch = Branch::try_from(closed.branch().as_ref().to_owned()).ignoring(Ignored::Unbranched)?;
        Some(Landed { number: closed.number(), branch, head: closed.head() })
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
        ground: &Ground<'_>,
        local: Local,
        persistence: Persistence,
        merges: Merges,
        then: K,
    ) -> Located<K>
    where
        K::Next: Driven,
    {
        let queued = local.queue.map(|file| ground.resolved(&file));
        let installs = Reconciling::taken(ground);
        match (local.checkout.map(|checkout| ground.resolved(&checkout)), queued) {
            (Some(checkout), Some(file)) => {
                let queue = Read(file.file());
                let ledger = Ledger { file, from: ground.rendered(&checkout) };
                Located::Queueing(Queueing { queue, checkout, persistence, merges, installs, ledger, then })
            }
            (Some(checkout), None) => {
                let (queue, withheld) = (Queue::default(), Escalations::Withheld);
                let begun = Reconciles::begun(checkout, queue, persistence, merges, installs, withheld, then);
                Located::Observing(Boxed::new(begun))
            }
            (None, _queue) => Located::Ended(then.take(Err(Failure::Uncheckedout))),
        }
    }

    pub fn taken(ground: &Ground<'_>) -> Installs {
        Installs::Taken(Site { scratch: ground.kept(Kept::Agents), workspace: ground.workspace().clone() })
    }
}

impl Batches {
    fn added<T>(items: Vec<T>, item: T) -> Vec<T> {
        items.into_iter().chain([item]).collect()
    }

    fn with(self, action: &Action, directory: &Location) -> Batches {
        let at = directory.clone();
        match action {
            Action::Cancel(run) => {
                Batches { cancels: Batches::added(self.cancels, RunCancel { run: *run, directory: at }), ..self }
            }
            Action::Update(pull) => {
                Batches { updates: Batches::added(self.updates, BranchUpdate { pull: *pull, directory: at }), ..self }
            }
            Action::Merge { pull, head } => {
                let merge = PullMerge { pull: *pull, head: *head, directory: at };
                Batches { merges: Batches::added(self.merges, merge), ..self }
            }
            Action::Dispatch { pull, branch } => {
                let dispatch = MutantsDispatch { branch: branch.clone(), pull: *pull, directory: at };
                Batches { dispatches: Batches::added(self.dispatches, dispatch), ..self }
            }
            Action::Escalate(raised) => Batches { raised: Batches::added(self.raised, raised.clone()), ..self },
            Action::Install(main) => Batches { built: self.built.or(Some(*main)), ..self },
            Action::Remove { checkout, branch, .. } => Batches {
                removals: Batches::added(self.removals, WorktreeRemove::Here { directory: checkout.clone() }),
                branches: Batches::added(self.branches, branch.clone()),
                ..self
            },
        }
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
        escalations: Escalations,
        then: K,
    ) -> Observing<K> {
        let directory = checkout.inner().clone();
        let (main, installed, landed, worktrees) = match &installs {
            Installs::Withheld => (Vec::new(), Vec::new(), Vec::new(), Vec::new()),
            Installs::Taken(site) => (
                vec![MainHead { directory: directory.clone() }],
                vec![InstalledHead { directory: site.workspace.inner().clone() }],
                vec![ClosedPulls { directory: directory.clone() }],
                vec![WorktreeList { directory: directory.clone() }],
            ),
        };
        let heads = Heads::default();
        let (unmade, missed) = (None, Vec::new());
        let reconciles =
            Reconciles { checkout, queue, persistence, merges, installs, escalations, heads, unmade, missed, then };
        Observing { pulls: OpenPulls { directory }, main, installed, closed: landed, worktrees, reconciles }
    }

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
            landed: closed.filter_map(|landed| Reconciling::landed(&landed)).collect(),
            checkouts: worktrees.flat_map(|listing| Reconciling::checkouts(&listing)).collect(),
        };
        Reconciles { heads, unmade: unread, ..self }
    }

    fn judged(self, pulls: Vec<Pull>, runs: Vec<Run>, held: Vec<PullNumber>) -> Judged<K> {
        let Heads { main, installed, landed, checkouts } = self.heads.clone();
        let escalated = self.queue.raised();
        let observed = Observed { pulls, runs, escalated, held, main, installed, landed, checkouts };
        let carried = |action: &Action| match (action, &self.merges, &self.installs, &self.escalations) {
            (Action::Merge { .. }, Merges::Withheld, _, _)
            | (Action::Install(_) | Action::Remove { .. }, _, Installs::Withheld, _)
            | (Action::Escalate(_), _, _, Escalations::Withheld) => Carried::Withheld,
            (
                Action::Dispatch { .. }
                | Action::Cancel(_)
                | Action::Update(_)
                | Action::Merge { .. }
                | Action::Install(_)
                | Action::Remove { .. }
                | Action::Escalate(_),
                _,
                _,
                _,
            ) => Carried::Planned,
        };
        let emitted = |action: Action| Emitted { carried: carried(&action), action };
        let planned: Vec<Emitted> = observed.reconciled().into_iter().map(emitted).collect();
        let merging = Emitted::merging(&planned);
        match (&self.merges, merging.is_empty()) {
            (Merges::Taken { specs: Some(specs) }, false) => {
                let at = self.checkout.inner();
                let views = merging.iter().map(|pull| PullFiles { pull: *pull, directory: at.clone() }).collect();
                let checks = merging.iter().map(|pull| ChecksList { pull: *pull, directory: at.clone() }).collect();
                let folder = specs.clone();
                Judged::Viewing(Boxed::new(Viewing { views, checks, reconciles: self, planned, merging, folder }))
            }
            (Merges::Taken { .. } | Merges::Withheld, _) => self.advanced(planned),
        }
    }

    fn judging(self, planned: Vec<Emitted>, barred: &[Barred], specs: &[Spec]) -> Judged<K> {
        let judged: Vec<(PullNumber, Judgment)> = barred.iter().map(|bars| (bars.pull(), bars.judged(specs))).collect();
        let refusing = judged.iter().filter(|(_pull, judgment)| matches!(judgment, Judgment::Refused(_)));
        let refused: Vec<PullNumber> = refusing.map(|(pull, _judgment)| *pull).collect();
        let fresh = judged.into_iter().filter_map(|(pull, judgment)| match judgment {
            Judgment::Clear => None,
            Judgment::Refused(missed) | Judgment::Signalled(missed) => Some(Misses { pull, missed }),
        });
        let missed = self.missed.iter().cloned().chain(fresh).collect();
        Reconciles { missed, ..self }.advanced(Emitted::barred(planned, &refused))
    }

    fn advanced(self, planned: Vec<Emitted>) -> Judged<K> {
        let carrying = self.persistence == Persistence::File;
        let pending = planned.iter().filter(|emitted| carrying && emitted.carried == Carried::Planned);
        let directory = self.checkout.inner().clone();
        let batches = pending.fold(Batches::default(), |batches, emitted| batches.with(&emitted.action, &directory));
        let Batches { cancels, updates, merges, dispatches, raised, built, removals, branches } = batches;
        let install = match &self.installs {
            Installs::Taken(site) => built.map(|main| (main, site.clone())),
            Installs::Withheld => None,
        };
        let raising = match &self.escalations {
            Escalations::Taken(ledger) => (carrying && !(raised.is_empty() && self.missed.is_empty())).then(|| {
                Patched { file: ledger.file.clone(), patch: Queue::raising(&raised, &self.missed, &ledger.from) }
            }),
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

#[steps]
impl<'ground> Reconciling {
    #[asks(local: Read)]
    fn locating(
        ground: &'ground Ground<'ground>,
        persistence: Persistence,
        read: Result<Text, Refusal>,
    ) -> Located<Telling> {
        let local = Local::heard(read);
        let merges = Merges::Taken { specs: local.specs.as_ref().map(|folder| ground.resolved(folder)) };
        Reconciling::located(ground, local, persistence, merges, Telling(persistence))
    }
}

#[steps]
impl Reconciling {
    #[asks(queue: Read)]
    pub fn queueing<K: Edge<Result<Reconciled, Failure>>>(
        checkout: Place,
        persistence: Persistence,
        merges: Merges,
        installs: Installs,
        ledger: Ledger,
        then: K,
        read: Result<Text, Refusal>,
    ) -> Queued<K>
    where
        K::Next: Driven,
    {
        match Queue::heard(read) {
            Ok(queue) => {
                let escalations = Escalations::Taken(ledger);
                let begun = Reconciles::begun(checkout, queue, persistence, merges, installs, escalations, then);
                Queued::Observing(Boxed::new(begun))
            }
            Err(failure) => Queued::Ended(then.take(Err(failure))),
        }
    }

    #[asks(
        pulls: OpenPulls,
        main: Vec<MainHead>,
        installed: Vec<InstalledHead>,
        closed: Vec<ClosedPulls>,
        worktrees: Vec<WorktreeList>
    )]
    pub fn observing<K: Edge<Result<Reconciled, Failure>>>(
        reconciles: Reconciles<K>,
        opened: Result<Vec<Open>, Unanswered<JsonFailure>>,
        main: Vec<Result<Found, Unanswered<JsonFailure>>>,
        installed: Vec<Result<Versioned, Unanswered<Unversioned>>>,
        closed: Vec<Result<Vec<Closed>, Unanswered<JsonFailure>>>,
        worktrees: Vec<Result<Listing, Unanswered<Infallible>>>,
    ) -> Judged<K>
    where
        K::Next: Driven,
    {
        let seen = reconciles.seen(main, Seen { installed, closed, worktrees });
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

    #[asks(views: Vec<PullFiles>, checks: Vec<ChecksList>)]
    pub fn viewing<K: Edge<Result<Reconciled, Failure>>>(
        reconciles: Reconciles<K>,
        planned: Vec<Emitted>,
        merging: &[PullNumber],
        folder: &Place,
        viewed: Vec<Result<Viewed, Unanswered<JsonFailure>>>,
        listed: Vec<Result<Vec<Check>, Unanswered<JsonFailure>>>,
    ) -> Judged<K>
    where
        K::Next: Driven,
    {
        let answered = merging.iter().zip(viewed.into_iter().zip(listed));
        let (barred, unread) =
            answered.fold((Vec::new(), Vec::new()), |(barred, unread), (pull, answers)| match answers {
                (Ok(view), Ok(checks)) => (Batches::added(barred, Barred::new(*pull, view, &checks)), unread),
                (Err(_unviewed), _) => (barred, Batches::added(unread, *pull)),
                (_, Err(_unlisted)) => (barred, Batches::added(unread, *pull)),
            });
        let files: BTreeSet<Given> = barred.iter().flat_map(Barred::files).collect();
        let specs = files.iter().map(|file| Read(folder.joined(file).file())).collect();
        let held = Emitted::barred(planned, &unread);
        Judged::Reading(Boxed::new(Reading { specs, reconciles, planned: held, barred }))
    }

    #[asks(specs: Vec<Read>)]
    pub fn reading<K: Edge<Result<Reconciled, Failure>>>(
        reconciles: Reconciles<K>,
        planned: Vec<Emitted>,
        barred: &[Barred],
        read: Vec<Result<Text, Refusal>>,
    ) -> Judged<K>
    where
        K::Next: Driven,
    {
        reconciles.judging(planned, barred, &Barred::specs(read))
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

    #[asks(removals: Vec<WorktreeRemove>)]
    pub fn removing<K: Edge<Result<Reconciled, Failure>>>(
        reconciles: Reconciles<K>,
        planned: Vec<Emitted>,
        branches: Vec<Branch>,
        removed: Vec<Option<Ran>>,
    ) -> Deleting<K>
    where
        K::Next: Driven,
    {
        let gone =
            branches.into_iter().zip(&removed).filter(|(_branch, ran)| ran.as_ref().and_then(Ran::succeeded).is_some());
        let directory = reconciles.checkout.inner().clone();
        let deletions = gone.map(|(branch, _ran)| BranchDelete { branch, directory: directory.clone() }).collect();
        Deleting { deletions, reconciles, planned, removed }
    }

    #[asks(deletions: Vec<BranchDelete>)]
    pub fn deleting<K: Edge<Result<Reconciled, Failure>>>(
        reconciles: Reconciles<K>,
        planned: Vec<Emitted>,
        removed: Vec<Option<Ran>>,
        deleted: Vec<Option<Ran>>,
    ) -> Judged<K>
    where
        K::Next: Driven,
    {
        let released = removed
            .into_iter()
            .scan(deleted.into_iter(), |deletions, ran| {
                Some(ran.filter(|worktree| worktree.succeeded().is_some()).and_then(|_gone| deletions.next().flatten()))
            })
            .collect();
        reconciles.advanced(Emitted::carried(planned, Kind::Remove, released))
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
            Uttered::new(done.shown(), ended)
        }))
    }
}
