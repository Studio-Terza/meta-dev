use std::iter;

use console_ports::Shown;
use dispatch_ports::Ran;
use gh_ports::{CommitSha, PullNumber, RunId};
use machine::Edge;
use reconcile::{Action, Checkout, Kind, Landed, Raised};

use super::super::super::persistence::Persistence;
use super::super::emit::Applied;
use crate::cli::failure::Failure;
use crate::cli::request::{BranchName, Cause, Complaint, Encoded, Given, InstallStep, Misses, Place, Queue, Sha};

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
    pub missed: Vec<Misses>,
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

#[derive(newtype::Ours, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Followed {
    Updated(PullNumber),
    Behind(PullNumber),
}

#[derive(newtype::Ours, serde::Serialize, Debug)]
#[serde(rename_all = "kebab-case")]
enum Told {
    Dispatch { pull: PullNumber, branch: BranchName, carried: Carried },
    Cancel { run: RunId, carried: Carried },
    Update { pull: PullNumber, carried: Carried },
    Merge { pull: PullNumber, head: Sha, carried: Carried },
    Escalate { pull: PullNumber, cause: Cause, carried: Carried },
    Install { head: Sha, carried: Carried },
    Remove { pull: PullNumber, checkout: Given, carried: Carried },
    Unmade { step: InstallStep, said: Option<Complaint> },
}

#[derive(newtype::Ours, serde::Serialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Carried {
    Planned,
    Done,
    Refused,
    Withheld,
    Barred,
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
        Reconciles { unmade, ..self }.ended(Ok(Emitted::settled(planned, Kind::Install, carried)))
    }
}

impl Reconciled {
    pub fn refused(&self) -> impl Iterator<Item = &Action> {
        self.emitted.iter().filter(|emitted| emitted.carried == Carried::Refused).map(|emitted| &emitted.action)
    }

    pub fn said(&self) -> Option<Shown> {
        (!self.emitted.is_empty() || self.unmade.is_some()).then(|| self.shown())
    }

    pub fn shown(&self) -> Shown {
        let unmade = self.unmade.iter().map(|failed| Told::Unmade { step: failed.step, said: failed.said.clone() });
        let told = self.emitted.iter().map(Told::from).chain(unmade);
        let lines = told.flat_map(|step| [Encoded::lines([&step]).read().to_owned(), String::from("\n")]);
        Shown::said(lines.collect::<String>())
    }

    pub fn escalation(&self, pull: PullNumber) -> Option<&Raised> {
        self.emitted.iter().find_map(|emitted| {
            let Action::Escalate(raised) = &emitted.action else { return None };
            Some(raised).filter(|done| emitted.carried == Carried::Done && done.pull == pull)
        })
    }

    pub fn installed(&self) -> Result<Installed, Unmade> {
        self.unmade.clone().map_or(Ok(Installed), Err)
    }

    pub fn followed(&self) -> Vec<Followed> {
        self.emitted
            .iter()
            .filter_map(|emitted| {
                let Action::Update(pull) = emitted.action else { return None };
                match emitted.carried {
                    Carried::Done => Some(Followed::Updated(pull)),
                    Carried::Refused => Some(Followed::Behind(pull)),
                    Carried::Planned | Carried::Withheld | Carried::Barred => None,
                }
            })
            .collect()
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
        Emitted::settled(planned, Kind::Escalate, carried)
    }

    pub(super) fn merging(planned: &[Emitted]) -> Vec<PullNumber> {
        let pending = planned.iter().filter(|emitted| emitted.carried == Carried::Planned);
        pending
            .filter_map(|emitted| match emitted.action {
                Action::Merge { pull, .. } => Some(pull),
                Action::Dispatch { .. }
                | Action::Cancel(_)
                | Action::Update(_)
                | Action::Escalate(_)
                | Action::Install(_)
                | Action::Remove { .. } => None,
            })
            .collect()
    }

    pub(super) fn barred(planned: Vec<Emitted>, barred: &[PullNumber]) -> Vec<Emitted> {
        let held = |emitted: &Emitted| match emitted.action {
            Action::Merge { pull, .. } => emitted.carried == Carried::Planned && barred.contains(&pull),
            Action::Dispatch { .. }
            | Action::Cancel(_)
            | Action::Update(_)
            | Action::Escalate(_)
            | Action::Install(_)
            | Action::Remove { .. } => false,
        };
        let marked =
            |emitted: Emitted| if held(&emitted) { Emitted { carried: Carried::Barred, ..emitted } } else { emitted };
        planned.into_iter().map(marked).collect()
    }

    fn settled(planned: Vec<Emitted>, kind: Kind, carried: Carried) -> Vec<Emitted> {
        Emitted::marked(planned, kind, iter::repeat(carried))
    }

    pub(super) fn carried(planned: Vec<Emitted>, kind: Kind, heard: Vec<Option<Ran>>) -> Vec<Emitted> {
        let answers = heard.into_iter().map(|answer| match answer.as_ref().and_then(Ran::succeeded) {
            Some(_printed) => Carried::Done,
            None => Carried::Refused,
        });
        Emitted::marked(planned, kind, answers)
    }

    fn marked(planned: Vec<Emitted>, kind: Kind, answers: impl Iterator<Item = Carried>) -> Vec<Emitted> {
        let asked = |emitted: &Emitted| emitted.carried == Carried::Planned && Kind::from(&emitted.action) == kind;
        let marked = planned.into_iter().scan(answers, |pending, emitted| {
            let answered = asked(&emitted).then(|| pending.next().unwrap_or(Carried::Refused));
            Some(match answered {
                Some(carried) => Emitted { carried, ..emitted },
                None => emitted,
            })
        });
        marked.collect()
    }
}

impl From<&Emitted> for Told {
    fn from(emitted: &Emitted) -> Told {
        let carried = emitted.carried;
        let sha = |head: &CommitSha| Sha::new(head.to_string());
        match &emitted.action {
            Action::Dispatch { pull, branch } => {
                Told::Dispatch { pull: *pull, branch: BranchName::new(branch.to_string()), carried }
            }
            Action::Cancel(run) => Told::Cancel { run: *run, carried },
            Action::Update(pull) => Told::Update { pull: *pull, carried },
            Action::Merge { pull, head } => Told::Merge { pull: *pull, head: sha(head), carried },
            Action::Escalate(raised) => Told::Escalate { pull: raised.pull, cause: Cause::from(raised.cause), carried },
            Action::Install(head) => Told::Install { head: sha(head), carried },
            Action::Remove { pull, checkout, .. } => {
                Told::Remove { pull: *pull, checkout: Given::new(checkout.clone()), carried }
            }
        }
    }
}
