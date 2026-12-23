use console_ports::Shown;
use design_ports::Versioned;
use dispatch_ports::Ran;
use file_ports::{Joint, Text};
use gh_ports::{CommitSha, PullNumber, RunId};
use invariants::Ignoring;
use machine::{Driven, Edge, Refusal, Unlock, Written};
use reconcile::{Checkout, Dispatch, Landed, Merge, Plan, Raised, Removal};
use timer_ports::Wall;

use super::super::super::persistence::Persistence;
use super::super::emit::Applied;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{
    BranchName, Cause, Churned, Complaint, Encoded, Given, InstallStep, Misses, Origin, Place, Queue, Sha,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Merges {
    Taken { specs: Option<Place> },
    Withheld,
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
}

#[derive(Clone, Debug, Default)]
pub struct Heads {
    pub main: Option<CommitSha>,
    pub installed: Option<Versioned>,
    pub landed: Vec<Landed>,
    pub checkouts: Vec<Checkout>,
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
    pub installs: Site,
    pub escalations: Escalations,
    pub heads: Heads,
    pub installed: Result<Installed, Unmade>,
    pub missed: Vec<Misses>,
    pub churned: Vec<Churned>,
    pub then: K,
}

#[derive(Debug)]
pub struct Reconciled {
    pub carrying: Carrying,
    pub installed: Result<Installed, Unmade>,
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
pub struct Carried<E, Stay> {
    effect: E,
    outcome: Outcome<Stay>,
}

#[derive(Clone, Debug, Default)]
pub struct Carrying {
    installs: Vec<Carried<CommitSha, Never>>,
    cancels: Vec<Carried<RunId, Never>>,
    updates: Vec<Carried<PullNumber, Never>>,
    dispatches: Vec<Carried<Dispatch, Never>>,
    escalations: Vec<Carried<Raised, Queued>>,
    merges: Vec<Carried<Merge, Merged>>,
    removals: Vec<Carried<Removal, Never>>,
}

#[derive(Debug)]
pub(super) enum Heard {
    Moved { cancelled: Vec<Option<Ran>>, updated: Vec<Option<Ran>>, merged: Vec<Option<Ran>> },
    Dispatched(Vec<Option<Ran>>),
    Removed(Vec<Option<Ran>>),
}

#[derive(json_derive::Ours, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Outcome<Stay> {
    Planned,
    Done,
    Refused,
    #[serde(untagged)]
    Stayed(Stay),
}

#[derive(json_derive::Ours, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Never {}

#[derive(json_derive::Ours, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Queued {
    Withheld,
}

#[derive(json_derive::Ours, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Merged {
    Withheld,
    Barred,
}

#[derive(json_derive::Ours, serde::Serialize, Debug)]
#[serde(rename_all = "kebab-case")]
enum Told {
    Install { head: Sha, carried: Outcome<Never> },
    Cancel { run: RunId, carried: Outcome<Never> },
    Update { pull: PullNumber, carried: Outcome<Never> },
    Dispatch { pull: PullNumber, branch: BranchName, carried: Outcome<Never> },
    Escalate { pull: PullNumber, cause: Cause, carried: Outcome<Queued> },
    Merge { pull: PullNumber, head: Sha, carried: Outcome<Merged> },
    Remove { pull: PullNumber, checkout: Given, carried: Outcome<Never> },
    Unmade { step: InstallStep, said: Option<Complaint> },
}

impl<E, Stay: Copy> Carried<E, Stay> {
    fn all<Held: FromIterator<Carried<E, Stay>>>(effects: impl IntoIterator<Item = E>, outcome: Outcome<Stay>) -> Held {
        effects.into_iter().map(|effect| Carried { effect, outcome }).collect()
    }

    fn pending(items: &[Carried<E, Stay>]) -> impl Iterator<Item = &E> {
        items.iter().filter(|item| matches!(item.outcome, Outcome::Planned)).map(|item| &item.effect)
    }

    fn answered(items: Vec<Carried<E, Stay>>, heard: Vec<Option<Ran>>) -> Vec<Carried<E, Stay>> {
        let answers = heard.into_iter().map(|answer| match answer.as_ref().and_then(Ran::succeeded) {
            Some(_printed) => Outcome::Done,
            None => Outcome::Refused,
        });
        Carried::marked(items, answers)
    }

    fn marked(items: Vec<Carried<E, Stay>>, answers: impl Iterator<Item = Outcome<Stay>>) -> Vec<Carried<E, Stay>> {
        let marked = items.into_iter().scan(answers, |pending, item| {
            let outcome = match item.outcome {
                Outcome::Planned => pending.next().unwrap_or(Outcome::Refused),
                settled @ (Outcome::Done | Outcome::Refused | Outcome::Stayed(_)) => settled,
            };
            Some(Carried { outcome, ..item })
        });
        marked.collect()
    }

    fn completed(items: &[Carried<E, Stay>]) -> Result<Completed, Refused> {
        match items.iter().find(|item| matches!(item.outcome, Outcome::Refused)) {
            Some(_refused) => Err(Refused),
            None => Ok(Completed),
        }
    }
}

impl Carrying {
    pub(super) fn new(plan: Plan, merges: &Merges, escalations: &Escalations) -> Carrying {
        let landing = match merges {
            Merges::Taken { .. } => Outcome::Planned,
            Merges::Withheld => Outcome::Stayed(Merged::Withheld),
        };
        let ledger = match escalations {
            Escalations::Taken(_) => Outcome::Planned,
            Escalations::Withheld => Outcome::Stayed(Queued::Withheld),
        };
        Carrying {
            installs: Carried::all(plan.install, Outcome::Planned),
            cancels: Carried::all(plan.cancels, Outcome::Planned),
            updates: Carried::all(plan.updates, Outcome::Planned),
            dispatches: Carried::all(plan.dispatches, Outcome::Planned),
            escalations: Carried::all(plan.escalations, ledger),
            merges: Carried::all(plan.merges, landing),
            removals: Carried::all(plan.removals, Outcome::Planned),
        }
    }

    pub(super) fn install(&self) -> Option<CommitSha> {
        Carried::pending(&self.installs).next().copied()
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
            Ok(_written) => Outcome::Done,
            Err(_unqueued) => Outcome::Refused,
        };
        let answers = vec![outcome; self.escalations.len()];
        Carrying { escalations: Carried::marked(self.escalations, answers.into_iter()), ..self }
    }

    pub(super) fn barred(self, pulls: &[PullNumber]) -> Carrying {
        let judged = self.merges.into_iter().map(|carried| match carried.outcome {
            Outcome::Planned if pulls.contains(&carried.effect.pull) => {
                Carried { outcome: Outcome::Stayed(Merged::Barred), ..carried }
            }
            Outcome::Planned | Outcome::Done | Outcome::Refused | Outcome::Stayed(_) => carried,
        });
        Carrying { merges: judged.collect(), ..self }
    }

    fn installed(self, outcome: Outcome<Never>) -> Carrying {
        Carrying { installs: Carried::marked(self.installs, [outcome].into_iter()), ..self }
    }

    fn told(&self) -> Vec<Told> {
        let sha = |head: &CommitSha| Sha::new(Text::told(head));
        let install =
            self.installs.iter().map(|carried| Told::Install { head: sha(&carried.effect), carried: carried.outcome });
        let cancels = self.cancels.iter().map(|carried| Told::Cancel { run: carried.effect, carried: carried.outcome });
        let updates =
            self.updates.iter().map(|carried| Told::Update { pull: carried.effect, carried: carried.outcome });
        let dispatches = self.dispatches.iter().map(|carried| Told::Dispatch {
            pull: carried.effect.pull,
            branch: BranchName::new(Text::told(&carried.effect.branch)),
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
        Carried::completed(&self.installs)?;
        Carried::completed(&self.cancels)?;
        Carried::completed(&self.updates)?;
        Carried::completed(&self.dispatches)?;
        Carried::completed(&self.escalations)?;
        Carried::completed(&self.merges)?;
        Carried::completed(&self.removals)
    }
}

#[derive(machine_derive::State, Debug)]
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
        let Reconciles { unlock, installed, then, .. } = self;
        Unlocking { unlock, reconciled: reconciled.map(|carrying| Reconciled { carrying, installed }), then }
    }

    pub(super) fn yielded(self) -> K::Next {
        self.then.take(Ok(Reconciled { carrying: Carrying::default(), installed: Ok(Installed) }))
    }

    pub(super) fn installed(self, planned: Carrying, installed: Result<Installed, Unmade>) -> Unlocking<K> {
        let outcome = match installed {
            Ok(Installed) => Outcome::Done,
            Err(_) => Outcome::Refused,
        };
        Reconciles { installed, ..self }.ended(Ok(planned.installed(outcome)))
    }
}

impl Reconciled {
    pub fn completed(&self) -> Result<Completed, Refused> {
        self.carrying.completed()
    }

    pub fn said(&self) -> Option<Shown> {
        (!self.carrying.told().is_empty() || self.installed.is_err()).then(|| self.shown())
    }

    pub fn shown(&self) -> Shown {
        let unmade = match &self.installed {
            Ok(_installed) => None,
            Err(failed) => Some(Told::Unmade { step: failed.step, said: failed.said.clone() }),
        };
        let told: Vec<Told> = self.carrying.told().into_iter().chain(unmade).collect();
        told.iter().collect::<Encoded>().shown(Joint::Lines)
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
