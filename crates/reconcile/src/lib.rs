mod work;

use std::iter;
use std::num::NonZeroU32;

use design_ports::Versioned;
use file_ports::Location;
use gh_ports::{CommitSha, PullNumber, RunId, RunStatus as Status, Workflow};
use git_ports::Branch;
use newtype::{Newtype, Serialize};
use timer_ports::Elapsed;
pub use work::{Decision, Queued, Restart, Session, Working};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observed {
    pub pulls: Vec<Pull>,
    pub runs: Vec<Run>,
    pub escalated: Vec<PullNumber>,
    pub held: Vec<PullNumber>,
    pub main: Option<CommitSha>,
    pub installed: Option<Versioned>,
    pub landed: Vec<Landed>,
    pub checkouts: Vec<Checkout>,
    pub work: Option<Session>,
    pub queued: Queued,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Landed {
    pub number: PullNumber,
    pub branch: Branch,
    pub head: CommitSha,
    pub merged: Option<Elapsed>,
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
    pub since: Elapsed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Raised {
    pub pull: PullNumber,
    pub head: CommitSha,
    pub cause: Cause,
}

#[derive(Newtype, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Attempt(NonZeroU32);

impl Attempt {
    const FIRST: u32 = 1;

    #[must_use]
    pub fn first(self) -> Option<Attempt> {
        Some(self).filter(|attempt| attempt.0.get() == Attempt::FIRST)
    }
}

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

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    pub install: Option<CommitSha>,
    pub cancels: Vec<RunId>,
    pub updates: Vec<PullNumber>,
    pub dispatches: Vec<Dispatch>,
    pub escalations: Vec<Raised>,
    pub merges: Vec<Merge>,
    pub removals: Vec<Removal>,
    pub restart: Option<Restart>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dispatch {
    pub pull: PullNumber,
    pub branch: Branch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Merge {
    pub pull: PullNumber,
    pub head: CommitSha,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Removal {
    pub pull: PullNumber,
    pub checkout: Location,
    pub branch: Branch,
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
    pub fn reconciled(&self) -> Plan {
        let install = self.main.filter(|main| self.installed.is_none_or(|held| held.is(*main).is_none()));
        let removals = self.checkouts.iter().filter_map(|checkout| self.released(checkout)).collect();
        let settled = self.pulls.iter().map(|pull| self.settled(pull));
        let started = iter::once(Plan { install, removals, ..Plan::default() });
        let plan = started.chain(settled).reduce(Plan::joined).unwrap_or_default();
        let statuses = self.runs.iter().map(|run| run.status);
        let restart = self.work.as_ref().and_then(|work| work.restart(statuses, &self.decisions(work, &plan)));
        Plan { restart, ..plan }
    }

    fn decisions(&self, work: &Session, plan: &Plan) -> Vec<Decision> {
        let failed = self.pulls.iter().flat_map(|pull| {
            [Workflow::Ci, Workflow::Mutants].into_iter().filter_map(move |workflow| {
                let latest = self.latest(pull, workflow)?;
                let failing = self.gate(pull, workflow) == Gate::Failing;
                let decision = failing.then_some(Decision::Failed { pull: pull.number, head: pull.head, workflow })?;
                work.unheard(decision, latest.since)
            })
        });
        let merged = plan.merges.iter().map(|merge| Decision::Merged { pull: merge.pull });
        let landed = self
            .landed
            .iter()
            .filter_map(|landed| work.unheard(Decision::Merged { pull: landed.number }, landed.merged?));
        failed.chain(merged).chain(landed).chain(work.waiting(self.queued)).collect()
    }

    fn released(&self, checkout: &Checkout) -> Option<Removal> {
        let open = self.pulls.iter().find(|pull| pull.branch == checkout.branch);
        let landed = self.landed.iter().find(|landed| landed.branch == checkout.branch && landed.head == checkout.head);
        let pull = landed.filter(|_landed| open.is_none())?.number;
        Some(Removal { pull, checkout: checkout.path.clone(), branch: checkout.branch.clone() })
    }

    fn settled(&self, pull: &Pull) -> Plan {
        let ours = |run: &&Run| run.branch == pull.branch;
        let gating = |run: &&Run| run.workflow != Workflow::Other;
        let gates = self.runs.iter().filter(ours).filter(gating);
        let stale = gates.filter(|run| run.head != pull.head && run.status == Status::Active);
        let cancels = stale.map(|run| run.id).collect();
        let verdicts = [Workflow::Ci, Workflow::Mutants].map(|workflow| self.gate(pull, workflow));
        let judged = match pull.merge {
            Mergeable::Behind => Plan { updates: vec![pull.number], ..Plan::default() },
            Mergeable::Clean | Mergeable::Conflicting => self.judged(pull, verdicts),
        };
        Plan { cancels, ..judged }
    }

    fn judged(&self, pull: &Pull, [ci, mutants]: [Gate; 2]) -> Plan {
        let conflict = (pull.merge == Mergeable::Conflicting).then_some(Cause::Conflicting);
        let cause = [ci, mutants].into_iter().filter_map(Gate::cause).chain(conflict).next();
        let raised = cause.map(|first| Raised { pull: pull.number, head: pull.head, cause: first });
        let escalations = raised.filter(|fresh| !self.escalated.contains(&fresh.pull)).into_iter().collect();
        let ready = ci == Gate::Green && pull.merge == Mergeable::Clean && !self.held.contains(&pull.number);
        let dispatches = (ready && mutants == Gate::Missing)
            .then(|| Dispatch { pull: pull.number, branch: pull.branch.clone() })
            .into_iter()
            .collect();
        let merges = (ready && mutants == Gate::Green)
            .then_some(Merge { pull: pull.number, head: pull.head })
            .into_iter()
            .collect();
        Plan { dispatches, escalations, merges, ..Plan::default() }
    }
}

impl Plan {
    #[must_use]
    pub fn joined(self, more: Plan) -> Plan {
        Plan {
            install: self.install.or(more.install),
            cancels: Plan::chained(self.cancels, more.cancels),
            updates: Plan::chained(self.updates, more.updates),
            dispatches: Plan::chained(self.dispatches, more.dispatches),
            escalations: Plan::chained(self.escalations, more.escalations),
            merges: Plan::chained(self.merges, more.merges),
            removals: Plan::chained(self.removals, more.removals),
            restart: self.restart.or(more.restart),
        }
    }

    fn chained<T>(held: Vec<T>, added: Vec<T>) -> Vec<T> {
        held.into_iter().chain(added).collect()
    }
}

impl Observed {
    fn gating<'runs>(&'runs self, pull: &'runs Pull, workflow: Workflow) -> impl Iterator<Item = &'runs Run> {
        self.runs.iter().filter(move |run| run.branch == pull.branch && run.workflow == workflow)
    }

    fn latest<'runs>(&'runs self, pull: &'runs Pull, workflow: Workflow) -> Option<&'runs Run> {
        self.gating(pull, workflow).filter(|run| run.head == pull.head).max_by_key(|run| run.id)
    }

    fn gate(&self, pull: &Pull, workflow: Workflow) -> Gate {
        let gating = || self.gating(pull, workflow);
        self.latest(pull, workflow).map_or(Gate::Missing, |run| match (run.status, run.attempt.first()) {
            (Status::Active, _) => Gate::Waiting,
            (Status::Passed, Some(_first)) => Gate::Green,
            (Status::Passed, None) => Gate::Raised(Cause::Rerun(workflow)),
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
