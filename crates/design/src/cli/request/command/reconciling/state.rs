use console_ports::Shown;
use dispatch_ports::Ran;
use file_ports::Location;
use gh_ports::{BranchUpdate, CommitSha, MutantsDispatch, Open, PullMerge, PullNumber, RunCancel, RunId};
use git_ports::{Branch, BranchDelete, Checkout, WorktreeRemove};
use invariants::Ignoring;
use machine::{Driven, Edge, Request, State, Unlock, Written};
use machine_derive::Asking;
use newtype::Newtype;
use reconcile::Step;

use super::super::emit::Patched;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{
    BranchName, Cause, Churned, Complaint, Encoded, Given, InstallStep, Origin, Place, Queue, Raising, Sha,
};

#[derive(Debug)]
pub struct Escalations {
    file: Option<Place>,
    from: Given,
    missed: Vec<Raising>,
    churned: Vec<Churned>,
}

#[derive(Debug)]
pub struct Ending<K> {
    unlock: Option<Unlock>,
    unmade: Option<Unmade>,
    then: K,
}

#[derive(Debug)]
pub struct Reconciled {
    carrying: Carrying,
    unmade: Option<Unmade>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Installed;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Completed;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Refused;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unmade {
    step: InstallStep,
    said: Option<Complaint>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Carried<E, O> {
    effect: E,
    outcome: O,
}

#[derive(Debug)]
struct Dispatch {
    pull: PullNumber,
    branch: Branch,
}

#[derive(Debug)]
struct Merge {
    pull: PullNumber,
    head: CommitSha,
}

#[derive(Debug)]
struct Raised {
    pull: PullNumber,
    cause: Cause,
}

#[derive(Debug)]
pub(super) struct Removal {
    pull: PullNumber,
    checkout: Checkout,
}

#[derive(Debug)]
pub(super) struct Decided {
    open: Open,
    step: Step,
    superseded: Vec<RunId>,
}

#[derive(Debug, Default)]
pub struct Carrying {
    install: Option<Carried<CommitSha, Made>>,
    cancels: Vec<Carried<RunId, Attempted>>,
    updates: Vec<Carried<PullNumber, Attempted>>,
    dispatches: Vec<Carried<Dispatch, Attempted>>,
    escalations: Vec<Carried<Raised, Queued>>,
    merges: Vec<Carried<Merge, Merged>>,
    removals: Vec<Carried<Removal, Made>>,
}

#[derive(Debug)]
pub(super) enum Heard {
    Moved { cancelled: Vec<Option<Ran>>, updated: Vec<Option<Ran>>, merged: Vec<Option<Ran>> },
    Dispatched(Vec<Option<Ran>>),
    Removed(Vec<Option<Ran>>),
}

#[derive(json_derive::Ours, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Attempted {
    Planned,
    Done,
    Refused,
}

#[derive(json_derive::Ours, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Merged {
    Planned,
    Done,
    Refused,
    Withheld,
    Barred,
}

#[derive(json_derive::Ours, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Queued {
    Planned,
    Done,
    Refused,
    Withheld,
}

#[derive(json_derive::Ours, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Made {
    Planned,
    Done,
    Refused,
}

pub(super) trait Outcome: Copy + PartialEq {
    const PLANNED: Self;
    const DONE: Self;
    const REFUSED: Self;
}

#[derive(json_derive::Ours, serde::Serialize, Debug)]
#[serde(rename_all = "kebab-case")]
enum Told {
    Install { head: Sha, carried: Made },
    Cancel { run: RunId, carried: Attempted },
    Update { pull: PullNumber, carried: Attempted },
    Dispatch { pull: PullNumber, branch: BranchName, carried: Attempted },
    Escalate { pull: PullNumber, cause: Cause, carried: Queued },
    Merge { pull: PullNumber, head: Sha, carried: Merged },
    Remove { pull: PullNumber, checkout: Given, carried: Made },
    Unmade { step: InstallStep, said: Option<Complaint> },
}

impl Outcome for Attempted {
    const PLANNED: Attempted = Attempted::Planned;
    const DONE: Attempted = Attempted::Done;
    const REFUSED: Attempted = Attempted::Refused;
}

impl Outcome for Merged {
    const PLANNED: Merged = Merged::Planned;
    const DONE: Merged = Merged::Done;
    const REFUSED: Merged = Merged::Refused;
}

impl Outcome for Queued {
    const PLANNED: Queued = Queued::Planned;
    const DONE: Queued = Queued::Done;
    const REFUSED: Queued = Queued::Refused;
}

impl Outcome for Made {
    const PLANNED: Made = Made::Planned;
    const DONE: Made = Made::Done;
    const REFUSED: Made = Made::Refused;
}

impl Escalations {
    pub(super) fn new(file: Option<Place>, from: Given) -> Escalations {
        Escalations { file, from, missed: Vec::new(), churned: Vec::new() }
    }

    pub(super) fn queued(&self) -> Queued {
        self.file.as_ref().map_or(Queued::Withheld, |_file| Queued::Planned)
    }

    pub(super) fn missing(self, fresh: Vec<Raising>) -> Escalations {
        Escalations { missed: self.missed.into_iter().chain(fresh).collect(), ..self }
    }

    pub(super) fn churning(self, fresh: Vec<Churned>) -> Escalations {
        Escalations { churned: self.churned.into_iter().chain(fresh).collect(), ..self }
    }

    pub(super) fn settled(self) -> Escalations {
        Escalations::new(self.file, self.from)
    }

    pub(super) fn raising(&self, queue: &Queue, planned: &Carrying) -> Option<Patched> {
        let file = self.file.clone()?;
        let raised: Vec<Raising> = planned.raised().chain(self.missed.iter().cloned()).collect();
        let quiet = raised.is_empty() && self.churned.is_empty();
        (!quiet).then(|| Patched::new(file, queue.raising(raised, &self.churned, &self.from)))
    }
}

impl<E, O: Outcome> Carried<E, O> {
    fn all(effects: impl IntoIterator<Item = E>, outcome: O) -> Vec<Carried<E, O>> {
        effects.into_iter().map(|effect| Carried { effect, outcome }).collect()
    }

    fn pending(items: &[Carried<E, O>]) -> impl Iterator<Item = &E> {
        items.iter().filter(|item| item.outcome == O::PLANNED).map(|item| &item.effect)
    }

    fn answered(items: Vec<Carried<E, O>>, heard: Vec<Option<Ran>>) -> Vec<Carried<E, O>> {
        let answers = heard.into_iter().map(|answer| match answer.as_ref().and_then(Ran::succeeded) {
            Some(_printed) => O::DONE,
            None => O::REFUSED,
        });
        Carried::marked(items, answers)
    }

    fn settled(items: Vec<Carried<E, O>>, outcome: O) -> Vec<Carried<E, O>> {
        let answers = vec![outcome; items.len()];
        Carried::marked(items, answers.into_iter())
    }

    fn marked(items: Vec<Carried<E, O>>, answers: impl Iterator<Item = O>) -> Vec<Carried<E, O>> {
        let marked = items.into_iter().scan(answers, |pending, item| {
            let outcome = if item.outcome == O::PLANNED { pending.next().unwrap_or(O::REFUSED) } else { item.outcome };
            Some(Carried { outcome, ..item })
        });
        marked.collect()
    }

    fn refused(&self) -> Option<&E> {
        (self.outcome == O::REFUSED).then_some(&self.effect)
    }
}

impl Removal {
    pub(super) fn new(pull: PullNumber, checkout: Checkout) -> Removal {
        Removal { pull, checkout }
    }
}

impl Decided {
    pub(super) fn new(open: Open, step: Step, superseded: Vec<RunId>) -> Decided {
        Decided { open, step, superseded }
    }

    fn raised(&self) -> Option<Raised> {
        match self.step {
            Step::Escalate(cause) => Some(Raised { pull: self.open.number(), cause: Cause::from(cause) }),
            Step::Wait | Step::Update | Step::Dispatch | Step::Merge => None,
        }
    }
}

impl From<&Open> for Dispatch {
    fn from(open: &Open) -> Dispatch {
        Dispatch { pull: open.number(), branch: open.branch().clone() }
    }
}

impl From<&Open> for Merge {
    fn from(open: &Open) -> Merge {
        Merge { pull: open.number(), head: open.head() }
    }
}

impl Carrying {
    pub(super) fn new(install: Option<CommitSha>, removals: impl IntoIterator<Item = Removal>) -> Carrying {
        Carrying {
            install: install.map(|effect| Carried { effect, outcome: Made::Planned }),
            removals: Carried::all(removals, Made::Planned),
            ..Carrying::default()
        }
    }

    pub(super) fn decided(self, decided: &[Decided], merging: Merged, queuing: Queued) -> Carrying {
        let on = |step: Step| decided.iter().filter(move |each| each.step == step).map(|each| &each.open);
        let superseded = decided.iter().flat_map(|each| each.superseded.iter().copied());
        Carrying {
            cancels: Carried::all(superseded, Attempted::Planned),
            updates: Carried::all(on(Step::Update).map(Open::number), Attempted::Planned),
            dispatches: Carried::all(on(Step::Dispatch).map(Dispatch::from), Attempted::Planned),
            merges: Carried::all(on(Step::Merge).map(Merge::from), merging),
            escalations: Carried::all(decided.iter().filter_map(Decided::raised), queuing),
            ..self
        }
    }

    pub(super) fn install(&self) -> Option<CommitSha> {
        self.install.as_ref().filter(|install| install.outcome == Made::Planned).map(|install| install.effect)
    }

    pub(super) fn cancels(&self, origin: &Origin) -> Vec<RunCancel> {
        Carried::pending(&self.cancels).map(|run| origin.cancelling(*run)).collect()
    }

    pub(super) fn updates(&self, origin: &Origin) -> Vec<BranchUpdate> {
        Carried::pending(&self.updates).map(|pull| origin.updating(*pull)).collect()
    }

    pub(super) fn dispatches(&self, origin: &Origin) -> Vec<MutantsDispatch> {
        let pending = Carried::pending(&self.dispatches);
        pending.map(|dispatch| origin.dispatching(dispatch.branch.clone(), dispatch.pull)).collect()
    }

    pub(super) fn merges(&self, origin: &Origin) -> Vec<PullMerge> {
        Carried::pending(&self.merges).map(|merge| origin.merging(merge.pull, merge.head)).collect()
    }

    pub(super) fn merging(&self) -> Vec<PullNumber> {
        Carried::pending(&self.merges).map(|merge| merge.pull).collect()
    }

    pub(super) fn removals(&self) -> Vec<WorktreeRemove> {
        Carried::pending(&self.removals).map(|removal| removal.checkout.removal()).collect()
    }

    pub(super) fn deletions(&self, origin: &Origin, removed: &[Option<Ran>]) -> Vec<BranchDelete> {
        let gone = Carried::pending(&self.removals)
            .zip(removed)
            .filter(|(_removal, ran)| ran.as_ref().and_then(Ran::succeeded).is_some());
        gone.map(|(removal, _ran)| origin.deleting(&removal.checkout)).collect()
    }

    fn raised(&self) -> impl Iterator<Item = Raising> {
        Carried::pending(&self.escalations).map(|raised| Raising::new(raised.pull, raised.cause.clone()))
    }

    pub(super) fn heard(self, heard: Heard) -> Carrying {
        match heard {
            Heard::Moved { cancelled, updated, merged } => Carrying {
                cancels: Carried::answered(self.cancels, cancelled),
                updates: Carried::answered(self.updates, updated),
                merges: Carried::answered(self.merges, merged),
                ..self
            },
            Heard::Dispatched(dispatched) => {
                Carrying { dispatches: Carried::answered(self.dispatches, dispatched), ..self }
            }
            Heard::Removed(released) => Carrying { removals: Carried::answered(self.removals, released), ..self },
        }
    }

    pub(super) fn queued(self, queued: &Result<Written, Failure>) -> Carrying {
        let outcome = match queued {
            Ok(Written) => Queued::Done,
            Err(_unqueued) => Queued::Refused,
        };
        Carrying { escalations: Carried::settled(self.escalations, outcome), ..self }
    }

    pub(super) fn barred(self, pulls: &[PullNumber]) -> Carrying {
        let merges = self.merges.into_iter().map(|carried| match carried.outcome {
            Merged::Planned if pulls.contains(&carried.effect.pull) => Carried { outcome: Merged::Barred, ..carried },
            Merged::Planned | Merged::Done | Merged::Refused | Merged::Withheld | Merged::Barred => carried,
        });
        Carrying { merges: merges.collect(), ..self }
    }

    fn installed(self, outcome: Made) -> Carrying {
        let install = self.install.map(|carried| match carried.outcome {
            Made::Planned => Carried { outcome, ..carried },
            Made::Done | Made::Refused => carried,
        });
        Carrying { install, ..self }
    }

    fn told(&self) -> Vec<Told> {
        let sha = |head: &CommitSha| Sha::new(head.to_string());
        let install =
            self.install.iter().map(|carried| Told::Install { head: sha(&carried.effect), carried: carried.outcome });
        let cancels = self.cancels.iter().map(|carried| Told::Cancel { run: carried.effect, carried: carried.outcome });
        let updates =
            self.updates.iter().map(|carried| Told::Update { pull: carried.effect, carried: carried.outcome });
        let dispatches = self.dispatches.iter().map(|carried| Told::Dispatch {
            pull: carried.effect.pull,
            branch: BranchName::new(carried.effect.branch.to_string()),
            carried: carried.outcome,
        });
        let escalations = self.escalations.iter().map(|carried| Told::Escalate {
            pull: carried.effect.pull,
            cause: carried.effect.cause.clone(),
            carried: carried.outcome,
        });
        let merges = self.merges.iter().map(|carried| Told::Merge {
            pull: carried.effect.pull,
            head: sha(&carried.effect.head),
            carried: carried.outcome,
        });
        let removals = self.removals.iter().map(|carried| Told::Remove {
            pull: carried.effect.pull,
            checkout: Given::new(Location::from(carried.effect.checkout.to_string())),
            carried: carried.outcome,
        });
        install
            .chain(cancels)
            .chain(updates)
            .chain(dispatches)
            .chain(escalations)
            .chain(merges)
            .chain(removals)
            .collect()
    }

    fn completed(&self) -> Result<Completed, Refused> {
        let install = self.install.iter().any(|carried| carried.refused().is_some());
        let refused = install
            || self.cancels.iter().any(|carried| carried.refused().is_some())
            || self.updates.iter().any(|carried| carried.refused().is_some())
            || self.dispatches.iter().any(|carried| carried.refused().is_some())
            || self.escalations.iter().any(|carried| carried.refused().is_some())
            || self.merges.iter().any(|carried| carried.refused().is_some())
            || self.removals.iter().any(|carried| carried.refused().is_some());
        if refused { Err(Refused) } else { Ok(Completed) }
    }
}

#[derive(Asking, Debug)]
pub struct Unlocking<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    unlock: Option<Unlock>,
    reconciled: Result<Reconciled, Failure>,
    then: K,
}

impl<K: Edge<Result<Reconciled, Failure>>> State for Unlocking<K>
where
    K::Next: Driven,
{
    type Next = K::Next;

    fn next(self, released: <Self::Asks as Request>::Answer) -> K::Next {
        let _released = released.and_then(|unlocked| unlocked.ignoring(Ignored::Unreleased));
        self.then.take(self.reconciled)
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> Ending<K>
where
    K::Next: Driven,
{
    pub(super) fn new(then: K) -> Ending<K> {
        Ending { unlock: None, unmade: None, then }
    }

    pub(super) fn locked(self, unlock: Option<Unlock>) -> Ending<K> {
        Ending { unlock, ..self }
    }

    pub(super) fn unread(self, unmade: Option<Unmade>) -> Ending<K> {
        Ending { unmade, ..self }
    }

    pub(super) fn ended(self, reconciled: Result<Carrying, Failure>) -> Unlocking<K> {
        let Ending { unlock, unmade, then } = self;
        Unlocking { unlock, reconciled: reconciled.map(|carrying| Reconciled { carrying, unmade }), then }
    }

    pub(super) fn yielded(self) -> K::Next {
        self.then.take(Ok(Reconciled { carrying: Carrying::default(), unmade: None }))
    }

    pub(super) fn failed(self, failure: Failure) -> K::Next {
        self.then.take(Err(failure))
    }

    pub(super) fn installed(self, planned: Carrying, made: Result<Installed, Unmade>) -> Unlocking<K> {
        let (outcome, unmade) = match made {
            Ok(Installed) => (Made::Done, None),
            Err(failed) => (Made::Refused, Some(failed)),
        };
        self.unread(unmade).ended(Ok(planned.installed(outcome)))
    }
}

impl Reconciled {
    pub fn completed(&self) -> Result<Completed, Refused> {
        self.carrying.completed()
    }

    pub fn said(&self) -> Option<Shown> {
        (!self.carrying.told().is_empty() || self.unmade.is_some()).then(|| self.shown())
    }

    pub fn shown(&self) -> Shown {
        let unmade = self.unmade.iter().map(|failed| Told::Unmade { step: failed.step, said: failed.said.clone() });
        let told = self.carrying.told().into_iter().chain(unmade);
        let lines = told.flat_map(|step| [Encoded::lines([&step]).read().to_owned(), String::from("\n")]);
        Shown::said(lines.collect::<String>())
    }

    pub fn installed(&self) -> Result<Installed, Unmade> {
        self.unmade.clone().map_or(Ok(Installed), Err)
    }
}

impl Unmade {
    pub fn said(step: InstallStep, said: Option<Complaint>) -> Unmade {
        Unmade { step, said }
    }
}

impl From<InstallStep> for Unmade {
    fn from(step: InstallStep) -> Unmade {
        Unmade { step, said: None }
    }
}
