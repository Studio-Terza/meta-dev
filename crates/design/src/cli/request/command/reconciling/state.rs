use std::fmt;

use console_ports::Shown;
use dispatch_ports::Ran;
use gh_ports::{CommitSha, PullNumber};
use machine::Edge;
use reconcile::{Action, Checkout, Kind, Landed, Raised};

use super::super::super::persistence::Persistence;
use super::super::emit::Applied;
use crate::cli::failure::Failure;
use crate::cli::request::{Cause, Complaint, Given, InstallStep, Place, Queue};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Merges {
    Taken,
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
}

#[derive(Clone, Debug, Default)]
pub struct Heads {
    pub main: Option<CommitSha>,
    pub installed: Option<CommitSha>,
    pub landed: Vec<Landed>,
    pub checkouts: Vec<Checkout>,
}

#[derive(Debug)]
pub struct Reconciles<K> {
    pub checkout: Place,
    pub queue: Queue,
    pub persistence: Persistence,
    pub merges: Merges,
    pub installs: Installs,
    pub escalations: Escalations,
    pub heads: Heads,
    pub unmade: Option<Unmade>,
    pub then: K,
}

#[derive(Debug)]
pub struct Reconciled {
    emitted: Vec<Emitted>,
    unmade: Option<Unmade>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Installed;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unmade {
    step: InstallStep,
    said: Option<Complaint>,
}

#[derive(Clone, Debug)]
pub struct Emitted {
    pub action: Action,
    pub carried: Carried,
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

impl<K: Edge<Result<Reconciled, Failure>>> Reconciles<K> {
    pub(super) fn ended(self, reconciled: Result<Vec<Emitted>, Failure>) -> K::Next {
        let unmade = self.unmade;
        self.then.take(reconciled.map(|emitted| Reconciled { emitted, unmade }))
    }

    pub(super) fn installed(self, planned: Vec<Emitted>, made: Result<Installed, Unmade>) -> K::Next {
        let (carried, unmade) = match made {
            Ok(Installed) => (Carried::Done, None),
            Err(failed) => (Carried::Refused, Some(failed)),
        };
        let emitted = planned
            .into_iter()
            .map(|emitted| match (&emitted.action, emitted.carried) {
                (Action::Install(_), Carried::Planned) => Emitted { carried, ..emitted },
                (
                    Action::Install(_)
                    | Action::Dispatch { .. }
                    | Action::Cancel(_)
                    | Action::Update(_)
                    | Action::Merge { .. }
                    | Action::Escalate(_)
                    | Action::Remove { .. },
                    Carried::Planned | Carried::Done | Carried::Refused | Carried::Withheld,
                ) => emitted,
            })
            .collect();
        Reconciles { unmade, ..self }.ended(Ok(emitted))
    }
}

impl Reconciled {
    pub fn refused(&self) -> impl Iterator<Item = &Action> {
        self.emitted.iter().filter(|emitted| emitted.carried == Carried::Refused).map(|emitted| &emitted.action)
    }

    pub fn kept(&self) -> Vec<Shown> {
        let refused = self.emitted.iter().filter(|emitted| emitted.carried == Carried::Refused);
        refused.filter(|emitted| Kind::from(&emitted.action) == Kind::Remove).map(Shown::said).collect()
    }

    pub fn escalation(&self, pull: PullNumber) -> Option<&Raised> {
        self.emitted.iter().find_map(|emitted| match (&emitted.action, emitted.carried) {
            (Action::Escalate(raised), Carried::Done) => Some(raised).filter(|done| done.pull == pull),
            (
                Action::Escalate(_)
                | Action::Dispatch { .. }
                | Action::Cancel(_)
                | Action::Update(_)
                | Action::Merge { .. }
                | Action::Install(_)
                | Action::Remove { .. },
                Carried::Planned | Carried::Done | Carried::Refused | Carried::Withheld,
            ) => None,
        })
    }

    pub fn installed(&self) -> Result<Installed, Unmade> {
        self.unmade.clone().map_or(Ok(Installed), Err)
    }

    pub fn followed(&self) -> Vec<Followed> {
        self.emitted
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
                    | Action::Install(_)
                    | Action::Remove { .. },
                    Carried::Planned | Carried::Done | Carried::Refused | Carried::Withheld,
                ) => None,
            })
            .collect()
    }
}

impl Unmade {
    pub fn said(step: InstallStep, said: Option<Complaint>) -> Unmade {
        Unmade { step, said }
    }

    pub fn step(&self) -> InstallStep {
        self.step
    }

    pub fn complaint(&self) -> Option<Complaint> {
        self.said.clone()
    }
}

impl From<InstallStep> for Unmade {
    fn from(step: InstallStep) -> Unmade {
        Unmade { step, said: None }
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
    pub(super) fn queued(planned: Vec<Emitted>, applied: Applied) -> Vec<Emitted> {
        let carried = match applied.queued {
            Ok(()) => Carried::Done,
            Err(_unqueued) => Carried::Refused,
        };
        planned
            .into_iter()
            .map(|emitted| match (&emitted.action, emitted.carried) {
                (Action::Escalate(_), Carried::Planned) => Emitted { carried, ..emitted },
                (
                    Action::Escalate(_)
                    | Action::Dispatch { .. }
                    | Action::Cancel(_)
                    | Action::Update(_)
                    | Action::Merge { .. }
                    | Action::Install(_)
                    | Action::Remove { .. },
                    Carried::Planned | Carried::Done | Carried::Refused | Carried::Withheld,
                ) => emitted,
            })
            .collect()
    }

    pub(super) fn carried(planned: Vec<Emitted>, kind: Kind, heard: Vec<Option<Ran>>) -> Vec<Emitted> {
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
        self.emitted.iter().try_for_each(|emitted| writeln!(formatter, "{emitted}"))?;
        self.unmade.as_ref().map_or(Ok(()), |unmade| writeln!(formatter, "the install's {} step failed", unmade.step))
    }
}

impl fmt::Display for Emitted {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.action {
            Action::Dispatch { pull, branch } => write!(formatter, "dispatch mutants for #{pull} on {branch}"),
            Action::Cancel(run) => write!(formatter, "cancel run {run}"),
            Action::Update(pull) => write!(formatter, "update #{pull} from main"),
            Action::Merge { pull, head } => write!(formatter, "merge #{pull} at {head}"),
            Action::Escalate(raised) => write!(formatter, "escalate #{}: {}", raised.pull, Cause::from(raised.cause)),
            Action::Install(head) => write!(formatter, "install {head}"),
            Action::Remove { pull, checkout, .. } => {
                write!(formatter, "remove {}, #{pull} is closed", checkout.display())
            }
        }?;
        match self.carried {
            Carried::Planned | Carried::Done => Ok(()),
            Carried::Refused => formatter.write_str(" (refused)"),
            Carried::Withheld => formatter.write_str(" (withheld)"),
        }
    }
}
