use console_ports::Shown;
use design_ports::Versioned;
use dispatch_ports::{Pid, Ran};
use gh_ports::{CommitSha, PullNumber, RunId};
use invariants::Ignoring;
use machine::{Driven, Edge, Refusal, Unlock, Written};
use reconcile::{Checkout, Dispatch, Landed, Merge, Plan, Raised, Removal, Session};
use timer_ports::Wall;

use super::super::super::persistence::Persistence;
use super::super::emit::Applied;
use super::tending::{Restarting, State, Tended, Work};
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{
    BranchName, Cause, Complaint, Encoded, Given, InstallStep, Misses, Origin, Place, Queue, Sha,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Merges {
    Taken { specs: Option<Place> },
    Withheld,
}

#[derive(Debug)]
pub enum Installs {
    Withheld,
    Taken(Site),
}

#[derive(Debug)]
pub enum Escalations {
    Withheld,
    Taken(Ledger),
}

#[derive(Clone, Debug)]
pub struct Ledger {
    pub file: Place,
    pub from: Given,
}

#[derive(Clone, Debug)]
pub struct Site {
    pub scratch: Place,
    pub workspace: Place,
    pub work: Option<Work>,
}

#[derive(Clone, Debug, Default)]
pub struct Heads {
    pub main: Option<CommitSha>,
    pub installed: Option<Versioned>,
    pub landed: Vec<Landed>,
    pub checkouts: Vec<Checkout>,
    pub work: Option<Session>,
}

#[derive(Clone, Debug)]
pub struct Seat {
    pub origin: Origin,
    pub now: Wall,
    pub lock: Place,
}

#[derive(Debug)]
pub struct Reconciles<K> {
    pub origin: Origin,
    pub now: Wall,
    pub unlock: Option<Unlock>,
    pub queue: Queue,
    pub persistence: Persistence,
    pub merges: Merges,
    pub installs: Installs,
    pub escalations: Escalations,
    pub heads: Heads,
    pub unmade: Option<Unmade>,
    pub missed: Vec<Misses>,
    pub then: K,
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
pub struct Carried<E, O> {
    effect: E,
    outcome: O,
}

#[derive(Clone, Debug, Default)]
pub struct Carrying {
    install: Option<Carried<CommitSha, Made>>,
    cancels: Vec<Carried<RunId, Attempted>>,
    updates: Vec<Carried<PullNumber, Attempted>>,
    dispatches: Vec<Carried<Dispatch, Attempted>>,
    escalations: Vec<Carried<Raised, Queued>>,
    merges: Vec<Carried<Merge, Merged>>,
    removals: Vec<Carried<Removal, Made>>,
    restart: Option<Carried<Restarting, Made>>,
}

#[derive(Debug)]
pub(super) enum Heard {
    Moved { cancelled: Vec<Option<Ran>>, updated: Vec<Option<Ran>>, merged: Vec<Option<Ran>> },
    Dispatched(Vec<Option<Ran>>),
    Removed(Vec<Option<Ran>>),
}

#[derive(newtype::Ours, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Attempted {
    Planned,
    Done,
    Refused,
}

#[derive(newtype::Ours, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Merged {
    Planned,
    Done,
    Refused,
    Withheld,
    Barred,
}

#[derive(newtype::Ours, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Queued {
    Planned,
    Done,
    Refused,
    Withheld,
}

#[derive(newtype::Ours, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Made {
    Planned,
    Done,
    Refused,
    Withheld,
}

pub(super) trait Outcome: Copy + PartialEq {
    const PLANNED: Self;
    const DONE: Self;
    const REFUSED: Self;
}

#[derive(newtype::Ours, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Followed {
    Updated(PullNumber),
    Behind(PullNumber),
}

#[derive(newtype::Ours, serde::Serialize, Debug)]
#[serde(rename_all = "kebab-case")]
enum Told {
    Install { head: Sha, carried: Made },
    Cancel { run: RunId, carried: Attempted },
    Update { pull: PullNumber, carried: Attempted },
    Dispatch { pull: PullNumber, branch: BranchName, carried: Attempted },
    Escalate { pull: PullNumber, cause: Cause, carried: Queued },
    Merge { pull: PullNumber, head: Sha, carried: Merged },
    Remove { pull: PullNumber, checkout: Given, carried: Made },
    Restart { replaced: Vec<Pid>, carried: Made },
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

impl<E, O: Outcome> Carried<E, O> {
    fn planned(effect: E, outcome: O) -> Carried<E, O> {
        Carried { effect, outcome }
    }

    fn all(effects: Vec<E>, outcome: O) -> Vec<Carried<E, O>> {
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

impl Carrying {
    pub(super) fn new(
        plan: Plan,
        state: State,
        merges: &Merges,
        installs: &Installs,
        escalations: &Escalations,
    ) -> Carrying {
        let site = match installs {
            Installs::Taken(_) => Made::Planned,
            Installs::Withheld => Made::Withheld,
        };
        let landing = match merges {
            Merges::Taken { .. } => Merged::Planned,
            Merges::Withheld => Merged::Withheld,
        };
        let ledger = match escalations {
            Escalations::Taken(_) => Queued::Planned,
            Escalations::Withheld => Queued::Withheld,
        };
        Carrying {
            install: plan.install.map(|head| Carried::planned(head, site)),
            cancels: Carried::all(plan.cancels, Attempted::Planned),
            updates: Carried::all(plan.updates, Attempted::Planned),
            dispatches: Carried::all(plan.dispatches, Attempted::Planned),
            escalations: Carried::all(plan.escalations, ledger),
            merges: Carried::all(plan.merges, landing),
            removals: Carried::all(plan.removals, site),
            restart: plan.restart.map(|restart| Carried::planned(Restarting { restart, state }, site)),
        }
    }

    pub(super) fn install(&self) -> Option<CommitSha> {
        self.install.as_ref().filter(|install| install.outcome == Made::Planned).map(|install| install.effect)
    }

    pub(super) fn cancels(&self) -> impl Iterator<Item = &RunId> {
        Carried::pending(&self.cancels)
    }

    pub(super) fn updates(&self) -> impl Iterator<Item = &PullNumber> {
        Carried::pending(&self.updates)
    }

    pub(super) fn dispatches(&self) -> impl Iterator<Item = &Dispatch> {
        Carried::pending(&self.dispatches)
    }

    pub(super) fn escalations(&self) -> impl Iterator<Item = &Raised> {
        Carried::pending(&self.escalations)
    }

    pub(super) fn merges(&self) -> impl Iterator<Item = &Merge> {
        Carried::pending(&self.merges)
    }

    pub(super) fn removals(&self) -> impl Iterator<Item = &Removal> {
        Carried::pending(&self.removals)
    }

    pub(super) fn restart(&self) -> Option<&Restarting> {
        self.restart.as_ref().filter(|restart| restart.outcome == Made::Planned).map(|restart| &restart.effect)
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

    pub(super) fn queued(self, applied: Applied) -> Carrying {
        let outcome = match applied.queued {
            Ok(()) => Queued::Done,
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
            Made::Done | Made::Refused | Made::Withheld => carried,
        });
        Carrying { install, ..self }
    }

    pub(super) fn restarted(self, tended: Tended) -> Carrying {
        let outcome = match tended {
            Tended::Resumed => Made::Done,
            Tended::Refused => Made::Refused,
        };
        let restart = self.restart.map(|carried| match carried.outcome {
            Made::Planned => Carried { outcome, ..carried },
            Made::Done | Made::Refused | Made::Withheld => carried,
        });
        Carrying { restart, ..self }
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
            cause: Cause::from(carried.effect.cause),
            carried: carried.outcome,
        });
        let merges = self.merges.iter().map(|carried| Told::Merge {
            pull: carried.effect.pull,
            head: sha(&carried.effect.head),
            carried: carried.outcome,
        });
        let removals = self.removals.iter().map(|carried| Told::Remove {
            pull: carried.effect.pull,
            checkout: Given::new(carried.effect.checkout.clone()),
            carried: carried.outcome,
        });
        let restart = self
            .restart
            .iter()
            .map(|carried| Told::Restart { replaced: carried.effect.pids(), carried: carried.outcome });
        install
            .chain(cancels)
            .chain(updates)
            .chain(dispatches)
            .chain(escalations)
            .chain(merges)
            .chain(removals)
            .chain(restart)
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
            || self.removals.iter().any(|carried| carried.refused().is_some())
            || self.restart.iter().any(|carried| carried.refused().is_some());
        if refused { Err(Refused) } else { Ok(Completed) }
    }
}

#[derive(machine::State, Debug)]
#[state(Next = K::Next, by = Unlocking::released)]
pub struct Unlocking<K: Edge<Result<Reconciled, Failure>>>
where
    K::Next: Driven,
{
    #[asks]
    unlock: Option<Unlock>,
    reconciled: Result<Reconciled, Failure>,
    then: K,
}

impl<K: Edge<Result<Reconciled, Failure>>> Unlocking<K>
where
    K::Next: Driven,
{
    fn released(state: Unlocking<K>, released: Option<Result<Written, Refusal>>) -> K::Next {
        let _released = released.and_then(|unlocked| unlocked.ignoring(Ignored::Unreleased));
        state.then.take(state.reconciled)
    }
}

impl<K: Edge<Result<Reconciled, Failure>>> Reconciles<K>
where
    K::Next: Driven,
{
    pub(super) fn ended(self, reconciled: Result<Carrying, Failure>) -> Unlocking<K> {
        let Reconciles { unlock, unmade, then, .. } = self;
        Unlocking { unlock, reconciled: reconciled.map(|carrying| Reconciled { carrying, unmade }), then }
    }

    pub(super) fn yielded(self) -> K::Next {
        self.then.take(Ok(Reconciled { carrying: Carrying::default(), unmade: None }))
    }

    pub(super) fn installed(self, planned: Carrying, made: Result<Installed, Unmade>) -> Unlocking<K> {
        let (outcome, unmade) = match made {
            Ok(Installed) => (Made::Done, None),
            Err(failed) => (Made::Refused, Some(failed)),
        };
        Reconciles { unmade, ..self }.ended(Ok(planned.installed(outcome)))
    }
}

impl Reconciled {
    pub fn completed(&self) -> Result<Completed, Refused> {
        self.carrying.completed()
    }

    pub fn dispatch(&self, pull: PullNumber) -> Option<Attempted> {
        let found = self.carrying.dispatches.iter().find(|carried| carried.effect.pull == pull);
        found.map(|carried| carried.outcome)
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

    pub fn escalation(&self, pull: PullNumber) -> Option<&Raised> {
        let done = self.carrying.escalations.iter().filter(|carried| carried.outcome == Queued::Done);
        done.map(|carried| &carried.effect).find(|raised| raised.pull == pull)
    }

    pub fn installed(&self) -> Result<Installed, Unmade> {
        self.unmade.clone().map_or(Ok(Installed), Err)
    }

    pub fn followed(&self) -> Vec<Followed> {
        let followed = self.carrying.updates.iter().filter_map(|carried| match carried.outcome {
            Attempted::Done => Some(Followed::Updated(carried.effect)),
            Attempted::Refused => Some(Followed::Behind(carried.effect)),
            Attempted::Planned => None,
        });
        followed.collect()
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

impl Followed {
    pub fn is(&self, pull: PullNumber) -> Option<&Followed> {
        match self {
            Followed::Updated(held) | Followed::Behind(held) => Some(held).filter(|number| **number == pull),
        }
        .map(|_held| self)
    }
}
