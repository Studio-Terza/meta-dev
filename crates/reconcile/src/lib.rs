use std::num::NonZeroU32;

use gh_ports::{CommitSha, PullNumber, RunId, RunStatus as Status, Workflow};
use git_ports::{Checkout, Standing, Tip};
use newtype_derive::{Deserialize, Newtype};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pull {
    tip: Tip,
    merge: Mergeable,
}

#[derive(strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mergeable {
    Clean,
    Behind,
    Conflicting,
}

#[derive(Newtype, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Tried(NonZeroU32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attempt {
    tried: Tried,
    status: Status,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    id: RunId,
    tip: Tip,
    workflow: Workflow,
    attempt: Attempt,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Runs(Vec<Run>);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Wait,
    Update,
    Dispatch,
    Merge,
    Escalate(Cause),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    Repeated(Workflow),
    Rerun(Workflow),
    Cancelled(Workflow),
    Conflicting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gate {
    Missing,
    Waiting,
    Failing,
    Green,
    Raised(Cause),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Landed {
    pull: PullNumber,
    tip: Tip,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Landings(Vec<Landed>);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Build(Option<CommitSha>);

impl Pull {
    #[must_use]
    pub fn new(tip: Tip, merge: Mergeable) -> Pull {
        Pull { tip, merge }
    }
}

impl Attempt {
    #[must_use]
    pub fn new(tried: Tried, status: Status) -> Attempt {
        Attempt { tried, status }
    }

    fn gate(self, workflow: Workflow, before: Option<Attempt>) -> Gate {
        match (self.status, before.map(|earlier| earlier.status)) {
            (Status::Active, _) => Gate::Waiting,
            (Status::Passed, _) if self.tried.0 == NonZeroU32::MIN => Gate::Green,
            (Status::Passed, _) => Gate::Raised(Cause::Rerun(workflow)),
            (Status::Failed, Some(Status::Failed)) => Gate::Raised(Cause::Repeated(workflow)),
            (Status::Failed, Some(Status::Active | Status::Passed | Status::Cancelled) | None) => Gate::Failing,
            (Status::Cancelled, _) => Gate::Raised(Cause::Cancelled(workflow)),
        }
    }
}

impl Run {
    #[must_use]
    pub fn new(id: RunId, tip: Tip, workflow: Workflow, attempt: Attempt) -> Run {
        Run { id, tip, workflow, attempt }
    }

    fn superseded(&self, pull: &Pull) -> Option<RunId> {
        let moved = self.tip.against(&pull.tip) == Standing::Moved;
        (moved && self.workflow != Workflow::Other && self.attempt.status == Status::Active).then_some(self.id)
    }
}

impl FromIterator<Run> for Runs {
    fn from_iter<Listed: IntoIterator<Item = Run>>(listed: Listed) -> Runs {
        Runs(listed.into_iter().collect())
    }
}

impl Runs {
    pub fn superseded(&self, pull: &Pull) -> impl Iterator<Item = RunId> {
        self.0.iter().filter_map(|run| run.superseded(pull))
    }

    #[must_use]
    pub fn step(&self, pull: &Pull) -> Step {
        match (pull.merge, self.gate(pull, Workflow::Ci), self.gate(pull, Workflow::Mutants)) {
            (Mergeable::Behind, _, _) => Step::Update,
            (Mergeable::Clean | Mergeable::Conflicting, Gate::Raised(cause), _)
            | (Mergeable::Clean | Mergeable::Conflicting, _, Gate::Raised(cause)) => Step::Escalate(cause),
            (Mergeable::Conflicting, _, _) => Step::Escalate(Cause::Conflicting),
            (Mergeable::Clean, Gate::Green, Gate::Missing) => Step::Dispatch,
            (Mergeable::Clean, Gate::Green, Gate::Green) => Step::Merge,
            (Mergeable::Clean, Gate::Green, Gate::Waiting | Gate::Failing)
            | (Mergeable::Clean, Gate::Missing | Gate::Waiting | Gate::Failing, _) => Step::Wait,
        }
    }

    fn gate(&self, pull: &Pull, workflow: Workflow) -> Gate {
        let gating = || self.0.iter().filter(|run| run.workflow == workflow);
        let latest = gating().filter(|run| run.tip.against(&pull.tip) == Standing::Same).max_by_key(|run| run.id);
        latest.map_or(Gate::Missing, |run| {
            let earlier = gating().filter(|before| before.id < run.id);
            let ours = earlier.filter(|before| before.tip.against(&pull.tip) != Standing::Elsewhere);
            run.attempt.gate(workflow, ours.max_by_key(|before| before.id).map(|before| before.attempt))
        })
    }
}

impl Step {
    #[must_use]
    pub fn held(self) -> Step {
        match self {
            Step::Dispatch | Step::Merge => Step::Wait,
            Step::Wait | Step::Update | Step::Escalate(_) => self,
        }
    }

    #[must_use]
    pub fn raised(self) -> Step {
        match self {
            Step::Escalate(_) => Step::Wait,
            Step::Wait | Step::Update | Step::Dispatch | Step::Merge => self,
        }
    }
}

impl Landed {
    #[must_use]
    pub fn new(pull: PullNumber, tip: Tip) -> Landed {
        Landed { pull, tip }
    }
}

impl FromIterator<Landed> for Landings {
    fn from_iter<Closed: IntoIterator<Item = Landed>>(closed: Closed) -> Landings {
        Landings(closed.into_iter().collect())
    }
}

impl Landings {
    #[must_use]
    pub fn released(&self, checkout: &Checkout, open: &[Tip]) -> Option<PullNumber> {
        let closed = open.iter().all(|tip| checkout.against(tip) == Standing::Elsewhere);
        let landed = self.0.iter().find(|landed| checkout.against(&landed.tip) == Standing::Same);
        landed.filter(|_landed| closed).map(|Landed { pull, .. }| *pull)
    }
}

impl From<CommitSha> for Build {
    fn from(head: CommitSha) -> Build {
        Build(Some(head))
    }
}

impl Build {
    #[must_use]
    pub fn install(self, main: Option<CommitSha>) -> Option<CommitSha> {
        main.filter(|head| self.0 != Some(*head))
    }
}
