use std::num::NonZeroU32;

use file_ports::Location;
use gh_ports::{CommitSha, PullNumber, RunId, RunStatus as Status, Workflow};
use git_ports::Branch;
use newtype::{Newtype, Wrapping};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observed {
    pub pulls: Vec<Pull>,
    pub runs: Vec<Run>,
    pub escalated: Vec<PullNumber>,
    pub held: Vec<PullNumber>,
    pub main: Option<CommitSha>,
    pub installed: Option<CommitSha>,
    pub landed: Vec<Landed>,
    pub checkouts: Vec<Checkout>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Landed {
    pub number: PullNumber,
    pub branch: Branch,
    pub head: CommitSha,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checkout {
    pub path: Location,
    pub branch: Branch,
    pub head: CommitSha,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pull {
    pub number: PullNumber,
    pub branch: Branch,
    pub head: CommitSha,
    pub merge: Mergeable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Run {
    pub id: RunId,
    pub branch: Branch,
    pub head: CommitSha,
    pub workflow: Workflow,
    pub attempt: Attempt,
    pub status: Status,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Raised {
    pub pull: PullNumber,
    pub head: CommitSha,
    pub cause: Cause,
}

#[derive(Newtype, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Attempt(NonZeroU32);

#[derive(strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mergeable {
    Clean,
    Behind,
    Conflicting,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    Repeated(Workflow),
    Rerun(Workflow),
    Cancelled(Workflow),
    Conflicting,
}

#[derive(strum::EnumDiscriminants, Clone, Debug, PartialEq, Eq)]
#[strum_discriminants(name(Kind), derive(strum::VariantArray))]
pub enum Action {
    Dispatch { pull: PullNumber, branch: Branch },
    Cancel(RunId),
    Update(PullNumber),
    Merge { pull: PullNumber, head: CommitSha },
    Escalate(Raised),
    Install(CommitSha),
    Remove { pull: PullNumber, checkout: Location, branch: Branch },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Gate {
    Missing,
    Waiting,
    Failing,
    Green,
    Raised(Cause),
}

impl Observed {
    #[must_use]
    pub fn reconciled(&self) -> Vec<Action> {
        let install = self.main.filter(|main| self.installed != Some(*main)).map(Action::Install);
        let settled = self.pulls.iter().flat_map(|pull| self.settled(pull));
        install
            .into_iter()
            .chain(settled)
            .chain(self.checkouts.iter().filter_map(|checkout| self.released(checkout)))
            .collect()
    }

    fn released(&self, checkout: &Checkout) -> Option<Action> {
        let open = self.pulls.iter().find(|pull| pull.branch == checkout.branch);
        let landed = self.landed.iter().find(|landed| landed.branch == checkout.branch && landed.head == checkout.head);
        let pull = landed.filter(|_landed| open.is_none())?.number;
        Some(Action::Remove { pull, checkout: checkout.path.clone(), branch: checkout.branch.clone() })
    }

    fn settled(&self, pull: &Pull) -> Vec<Action> {
        let ours = |run: &&Run| run.branch == pull.branch;
        let gating = |run: &&Run| run.workflow != Workflow::Other;
        let gates = self.runs.iter().filter(ours).filter(gating);
        let stale = gates.filter(|run| run.head != pull.head && run.status == Status::Active);
        let cancels = stale.map(|run| Action::Cancel(run.id));
        let verdicts = [Workflow::Ci, Workflow::Mutants].map(|workflow| self.gate(pull, workflow));
        let judged = match pull.merge {
            Mergeable::Behind => {
                vec![Action::Update(pull.number), Action::Dispatch { pull: pull.number, branch: pull.branch.clone() }]
            }
            Mergeable::Clean | Mergeable::Conflicting => self.judged(pull, verdicts),
        };
        cancels.chain(judged).collect()
    }

    fn judged(&self, pull: &Pull, [ci, mutants]: [Gate; 2]) -> Vec<Action> {
        let dispatch =
            (mutants == Gate::Missing).then(|| Action::Dispatch { pull: pull.number, branch: pull.branch.clone() });
        let conflict = (pull.merge == Mergeable::Conflicting).then_some(Cause::Conflicting);
        let cause = [ci, mutants].into_iter().filter_map(Gate::cause).chain(conflict).next();
        let raised = cause.map(|first| Raised { pull: pull.number, head: pull.head, cause: first });
        let escalations = raised.filter(|fresh| !self.escalated.contains(&fresh.pull)).map(Action::Escalate);
        let free = pull.merge == Mergeable::Clean && !self.held.contains(&pull.number);
        let green = [ci, mutants] == [Gate::Green; 2] && free;
        let merge = green.then_some(Action::Merge { pull: pull.number, head: pull.head });
        dispatch.into_iter().chain(escalations).chain(merge).collect()
    }

    fn gate(&self, pull: &Pull, workflow: Workflow) -> Gate {
        let gating = || self.runs.iter().filter(move |run| run.branch == pull.branch && run.workflow == workflow);
        let latest = gating().filter(|run| run.head == pull.head).max_by_key(|run| run.id);
        latest.map_or(Gate::Missing, |run| match (run.status, run.attempt.into_inner().get()) {
            (Status::Active, _) => Gate::Waiting,
            (Status::Passed, 1) => Gate::Green,
            (Status::Passed, _) => Gate::Raised(Cause::Rerun(workflow)),
            (Status::Failed, _) => {
                let earlier = gating().filter(|before| before.id < run.id);
                match earlier.max_by_key(|before| before.id).map(|before| before.status) {
                    Some(Status::Failed) => Gate::Raised(Cause::Repeated(workflow)),
                    Some(Status::Active | Status::Passed | Status::Cancelled) | None => Gate::Failing,
                }
            }
            (Status::Cancelled, _) => Gate::Raised(Cause::Cancelled(workflow)),
        })
    }
}

impl Gate {
    fn cause(self) -> Option<Cause> {
        match self {
            Gate::Raised(cause) => Some(cause),
            Gate::Missing | Gate::Waiting | Gate::Failing | Gate::Green => None,
        }
    }
}
