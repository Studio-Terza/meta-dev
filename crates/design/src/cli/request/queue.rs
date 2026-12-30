use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;

use cites::Cites;
use file_ports::{Kind, Location, Root, Text};
use gh_ports::{HeadName, PullNumber, PullState, Workflow};
use invariants::Ignoring;
use json_derive::Ours;
use machine::{Absent, Edge, Enters, Keyed, Patch, Read, Refusal, Stat, Written};
use machine_derive::{Edge, Keyed, Patch};
use newtype_derive::{Deserialize, Newtype, Serialize};
use pipeline::{Frontier, Stepping, Walk, Walked};
use reconcile::Step;
use toml_ports::Toml;

pub(crate) use super::cited::{Detail, DetailNumber, MessageRef, Project};
use super::ignored::Ignored;
use super::local::Local;
use super::spec::{Lane, Missed, Spec};
use super::words::Line;
use crate::cli::failure::Failure;

#[derive(Clone, Debug, Default, Keyed, Patch, Ours, PartialEq, Eq)]
#[keyed(list = "item")]
pub(crate) struct Queue {
    #[keyed(tag = "spec")]
    specs: BTreeMap<Detail, Awaited>,
    #[keyed(tag = "pull")]
    pulls: BTreeMap<PullNumber, Watched>,
    #[keyed(tag = "escalation")]
    escalations: BTreeMap<Scope, Escalated>,
    #[keyed(tag = "worktree")]
    worktrees: BTreeMap<Location, Kept>,
    #[keyed(tag = "ruling")]
    rulings: BTreeMap<Asked, Ruling>,
    #[keyed(tag = "uninstalled")]
    uninstalled: BTreeMap<PullNumber, Uninstalled>,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Edge, Ours, PartialEq, Eq)]
#[edge(on = Cleared, to = Absent, by = Absent::closed)]
pub(crate) struct Awaited {
    project: Project,
    detail: DetailNumber,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    landed: Option<Vec<PullNumber>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    churn: Vec<PullNumber>,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Edge, Ours, PartialEq, Eq)]
#[edge(on = Cleared, to = Absent, by = Absent::closed)]
#[serde(transparent)]
pub(crate) struct Watched(PullNumber);

#[derive(Clone, Debug, Ours, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Scope {
    Target(Target),
    Question(Detail),
    Churn(Detail),
    Directory(Location),
}

#[derive(Clone, Debug, Ours, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Asked {
    asked: MessageRef,
    ruled: Option<MessageRef>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Cleared;

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Edge, Ours, PartialEq, Eq)]
#[edge(from = Absent, on = Uninstalled, by = Absent::opened)]
#[edge(on = Cleared, to = Absent, by = Absent::closed)]
pub(crate) struct Uninstalled {
    merged: PullNumber,
    step: InstallStep,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    said: Option<Complaint>,
}

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Complaint(String);

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct BranchName(String);

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Segment(String);

#[derive(strum::Display, serde::Deserialize, serde::Serialize, Ours, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "kebab-case")]
#[serde(rename_all = "kebab-case")]
pub(crate) enum InstallStep {
    Observe,
    Unplaced,
    Fetch,
    Checkout,
    Build,
    Unchecked,
    Hooks,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Edge, Ours, PartialEq, Eq)]
#[edge(from = Absent, on = Escalated, by = Absent::opened)]
#[edge(on = Cleared, to = Absent, by = Absent::closed)]
pub(crate) struct Escalated {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    at: Option<Target>,
    cause: Cause,
    from: Location,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Target {
    Pull(PullNumber),
    Branch(BranchName),
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Cause {
    Blocked,
    Blocker(Blocker),
    Repeated(Workflow),
    Rerun(Workflow),
    Cancelled(Workflow),
    Conflicting,
    Missed(Vec<Missed>),
    Churn(Churn),
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Churn {
    area: Detail,
    pulls: Vec<PullNumber>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Churned {
    pull: PullNumber,
    area: Detail,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Raising {
    at: Target,
    cause: Cause,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Blocker {
    Design(Function),
    Question(Detail),
    Infrastructure,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq, PartialOrd, Ord)]
#[serde(transparent)]
pub(crate) struct Function(Vec<Segment>);

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Edge, Ours, PartialEq, Eq)]
#[edge(from = Absent, on = Kept, by = Absent::opened)]
#[edge(on = Cleared, to = Absent, by = Absent::closed)]
pub(crate) struct Kept {
    path: Location,
    held: Held,
    merged: PullNumber,
}

#[derive(strum::Display, serde::Deserialize, serde::Serialize, Ours, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "kebab-case")]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Held {
    NoCheckout,
    Unviewed,
    Unlisted,
    Unstatused,
    Dirty,
    Unpushed,
    Unremoved,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Edge, Ours, PartialEq, Eq)]
#[edge(on = Cleared, to = Absent, by = Absent::closed)]
pub(crate) struct Ruling {
    asked: MessageRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ruled: Option<MessageRef>,
}

#[derive(Debug, serde::Deserialize)]
pub struct Listed {
    number: PullNumber,
    state: PullState,
    title: Line,
    #[serde(rename = "headRefName")]
    branch: HeadName,
    body: Cites,
}

#[derive(Ours, Debug, serde::Serialize)]
pub(crate) struct Scheduled {
    next: Detail,
    title: Option<Line>,
}

pub(crate) trait Named {
    fn spec(&self, cited: &Detail) -> Option<Line>;

    fn owner(&self, message: &MessageRef) -> Option<Line>;
}

#[derive(Ours, Debug, serde::Serialize)]
#[serde(untagged)]
pub(crate) enum Open {
    Spec { spec: Awaited, title: Option<Line> },
    Pull { pull: PullNumber, title: Option<Line> },
    Escalation { escalation: Escalated, title: Option<Line> },
    Worktree { worktree: Kept, title: Option<Line> },
    Ruling { ruling: Ruling, said: Option<Line> },
    Uninstalled { uninstalled: Uninstalled, title: Option<Line> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Awaiting {
    Listed,
    Unlisted,
}

impl Queue {
    pub fn heard(read: Result<Text, Refusal>) -> Result<Queue, Failure> {
        let text = read.ignoring(Ignored::Unqueued);
        text.map_or(Ok(Queue::default()), |queued| queued.decoded::<Toml, Queue>().map_err(Failure::Unparsed))
    }

    pub fn escalation(at: Option<Target>, cause: Cause, from: &Location) -> QueuePatch {
        Queue::between(&Queue::default(), &Queue::default().escalated(at, cause, from))
    }

    pub fn locked(locked: Result<Written, Refusal>, read: Result<Text, Refusal>) -> Result<Queue, Failure> {
        locked.map_err(Failure::Unqueued).and_then(|_locked| Queue::heard(read))
    }

    pub fn raising(&self, raised: Vec<Raising>, churned: &[Churned], from: &Location) -> QueuePatch {
        let escalating = Escalating { queue: self.clone(), from };
        let escalated = Walk::stepped(escalating, raised).queue;
        let churning = Churning { queue: escalated, from };
        Queue::between(self, &Walk::stepped(churning, churned.iter().cloned()).queue)
    }

    pub fn awaits(&self, detail: &Detail) -> Awaiting {
        self.specs.get(detail).map_or(Awaiting::Unlisted, |_awaited| Awaiting::Listed)
    }

    pub fn stats(&self, home: &Root) -> Vec<Stat> {
        Directories::of(self).0.iter().map(|path| Stat::new(home.joined(path))).collect()
    }

    pub fn reads(&self, local: &Local) -> Vec<Read> {
        local.reads(&self.specs.keys().map(Detail::spec).collect())
    }

    pub fn open(&self) -> Option<&Queue> {
        Some(self).filter(|queue| **queue != Queue::default())
    }

    #[must_use]
    pub fn escalated(self, at: Option<Target>, cause: Cause, from: &Location) -> Queue {
        let escalated = Escalated { at, cause, from: from.clone() };
        self.opened(Scope::from(&escalated), escalated)
    }

    #[must_use]
    pub fn drained(self, landed: &[Listed], kinds: Vec<Kind>) -> Queue {
        let paths = Directories::of(&self).0.into_iter().zip(kinds);
        let gone: BTreeSet<Location> =
            paths.filter(|(_path, kind)| *kind == Kind::Missing).map(|(path, _kind)| path).collect();
        let settled: Vec<&Listed> = landed.iter().filter(|listed| listed.state != PullState::Open).collect();
        let citing: Vec<Citation> = settled
            .iter()
            .filter(|listed| listed.state == PullState::Merged)
            .flat_map(|listed| {
                listed.body.completed().map(|detail| Citation { detail: detail.clone(), pull: listed.number })
            })
            .collect();
        let specs = self.specs.into_iter().map(|(detail, awaited)| (detail, awaited.seen(&citing))).collect();
        let queue = Queue { specs, ..self };
        let closed = |citation: &&Citation| {
            queue.specs.get(&citation.detail).and_then(|awaited| awaited.closed(citation)).is_some()
        };
        let stranded = queue.escalations.keys().filter(|scope| match scope {
            Scope::Directory(path) => gone.contains(path),
            Scope::Target(_) | Scope::Question(_) | Scope::Churn(_) => false,
        });
        let closing = Closing {
            cited: citing.iter().filter(closed).map(|citation| citation.detail.clone()).collect(),
            watched: settled.iter().map(|listed| listed.number).collect(),
            scoped: settled.iter().flat_map(|listed| Scope::landed(listed)).chain(stranded.cloned()).collect(),
            removed: queue.worktrees.keys().filter(|path| gone.contains(path)).cloned().collect(),
            ruled: queue.rulings.keys().filter(|asked| asked.ruled.is_some()).cloned().collect(),
        };
        closing.closed(queue)
    }

    pub fn allowed(&self, pull: PullNumber, cites: &Cites, step: Step) -> Step {
        let asked = |detail: Detail| {
            let question = Cause::Blocker(Blocker::Question(detail));
            self.escalations.values().any(|escalated| escalated.cause == question)
        };
        let held = cites.details().cloned().any(asked);
        let raised = self.escalations.contains_key(&Scope::Target(Target::Pull(pull)));
        let answered = if held { step.held() } else { step };
        if raised { answered.raised() } else { answered }
    }

    #[must_use]
    pub fn installed(self) -> Queue {
        let merged: Vec<PullNumber> = self.uninstalled.keys().copied().collect();
        self.closed::<Uninstalled, PullNumber>(merged)
    }

    pub fn scheduled(&self, specs: &[Spec], landed: &[Listed]) -> Option<Scheduled> {
        let kind = |detail: &Detail| specs.iter().find_map(|spec| spec.lane(detail));
        let merged = landed.iter().filter(|listed| listed.state == PullState::Merged);
        let last = merged.max_by_key(|listed| listed.number).and_then(|listed| listed.body.details().find_map(kind));
        let ready: Vec<(&Detail, Lane)> = self
            .specs
            .keys()
            .filter_map(|detail| Some((detail, specs.iter().find_map(|spec| spec.ready(detail))?)))
            .collect();
        let lanes: Vec<Lane> = ready.iter().map(|(_detail, lane)| *lane).collect();
        let turn = Lane::turn(last, &lanes)?;
        let (next, _lane) = ready.into_iter().find(|(_detail, lane)| *lane == turn)?;
        Some(Scheduled { next: next.clone(), title: specs.iter().find_map(|spec| spec.title(next)) })
    }

    pub fn listed(&self, landed: &[Listed], named: &impl Named) -> Vec<Open> {
        let titled =
            |pull: &PullNumber| landed.iter().find(|listed| listed.number == *pull).map(|listed| listed.title.clone());
        let pulled = |escalated: &Escalated| match &escalated.at {
            Some(Target::Pull(pull)) => titled(pull),
            Some(Target::Branch(_)) | None => None,
        };
        let specs =
            self.specs.iter().map(|(detail, spec)| Open::Spec { spec: spec.clone(), title: named.spec(detail) });
        let pulls = self.pulls.keys().map(|pull| Open::Pull { pull: *pull, title: titled(pull) });
        let escalations =
            self.escalations.values().map(|held| Open::Escalation { escalation: held.clone(), title: pulled(held) });
        let worktrees =
            self.worktrees.values().map(|kept| Open::Worktree { worktree: kept.clone(), title: titled(&kept.merged) });
        let rulings = self
            .rulings
            .values()
            .map(|ruling| Open::Ruling { ruling: ruling.clone(), said: named.owner(&ruling.asked) });
        let uninstalled = self
            .uninstalled
            .values()
            .map(|failed| Open::Uninstalled { uninstalled: failed.clone(), title: titled(&failed.merged) });
        specs.chain(pulls).chain(escalations).chain(worktrees).chain(rulings).chain(uninstalled).collect()
    }

    fn opened<S, K>(self, key: K, state: S) -> Queue
    where
        Absent: Edge<S, Next = S>,
        Queue: Keyed<S, K>,
    {
        Keyed::<Absent, K>::moved(self, key, state)
    }

    fn closed<S, K>(self, keys: Vec<K>) -> Queue
    where
        Queue: Keyed<S, K>,
        S: Edge<Cleared, Next = Absent>,
    {
        Walk::walked(Clearing { queue: self, rest: keys.into_iter(), cleared: PhantomData::<S> })
    }
}

impl<State, Key, Keys> Frontier for Clearing<State, Keys>
where
    Queue: Keyed<State, Key>,
    State: Edge<Cleared, Next = Absent>,
    Keys: Iterator<Item = Key>,
{
    type Reached = Queue;

    fn stepped(mut self) -> Walked<Self, Queue> {
        match self.rest.next() {
            None => Walked::Reached(self.queue),
            Some(key) => {
                let queue = Keyed::<State, Key>::moved(self.queue, key, Cleared);
                Walked::Going(Clearing { queue, ..self })
            }
        }
    }
}

impl<'given> Stepping for Escalating<'given> {
    type Item = Raising;

    fn stepped(self, raising: Raising) -> Escalating<'given> {
        let Raising { at, cause } = raising;
        Escalating { queue: self.queue.escalated(Some(at), cause, self.from), from: self.from }
    }
}

impl Stepping for Churning<'_> {
    type Item = Churned;

    fn stepped(self, churned: Churned) -> Self {
        let Churning { queue: held, from } = self;
        let Churned { pull, area } = churned;
        let recorded = |(detail, awaited): (Detail, Awaited)| {
            let next = if detail == area { awaited.churned(pull) } else { awaited };
            (detail, next)
        };
        let queue = Queue { specs: held.specs.into_iter().map(recorded).collect(), ..held };
        let pulls = queue.specs.get(&area).map_or_default(|awaited| awaited.churn.clone());
        let raised = queue.escalations.contains_key(&Scope::Churn(area.clone()));
        let discussed = pulls.len() >= Churn::DISCUSSED && !raised;
        let escalated =
            if discussed { queue.escalated(None, Cause::Churn(Churn { area, pulls }), from) } else { queue };
        Churning { queue: escalated, from }
    }
}

impl Churn {
    const DISCUSSED: usize = 2;
}

impl Churned {
    pub fn new(pull: PullNumber, area: Detail) -> Churned {
        Churned { pull, area }
    }
}

impl Raising {
    pub fn new(pull: PullNumber, cause: Cause) -> Raising {
        Raising { at: Target::Pull(pull), cause }
    }
}

#[derive(Debug)]
struct Churning<'given> {
    queue: Queue,
    from: &'given Location,
}

#[derive(Clone, Debug)]
struct Citation {
    detail: Detail,
    pull: PullNumber,
}

#[derive(Debug)]
struct Clearing<State, Keys> {
    queue: Queue,
    rest: Keys,
    cleared: PhantomData<State>,
}

#[derive(Debug)]
struct Escalating<'given> {
    queue: Queue,
    from: &'given Location,
}

#[derive(Debug)]
struct Directories(BTreeSet<Location>);

#[derive(Debug)]
struct Closing {
    cited: Vec<Detail>,
    watched: Vec<PullNumber>,
    scoped: Vec<Scope>,
    removed: Vec<Location>,
    ruled: Vec<Asked>,
}

impl Closing {
    fn closed(self, queue: Queue) -> Queue {
        let Closing { cited, watched, scoped, removed, ruled } = self;
        queue
            .closed::<Awaited, Detail>(cited)
            .closed::<Watched, PullNumber>(watched)
            .closed::<Escalated, Scope>(scoped)
            .closed::<Kept, Location>(removed)
            .closed::<Ruling, Asked>(ruled)
    }
}

impl Directories {
    fn of(queue: &Queue) -> Directories {
        let escalated = queue.escalations.keys().filter_map(|scope| match scope {
            Scope::Directory(path) => Some(path),
            Scope::Target(_) | Scope::Question(_) | Scope::Churn(_) => None,
        });
        Directories(escalated.chain(queue.worktrees.keys()).cloned().collect())
    }
}

impl Awaited {
    fn seen(self, earlier: &[Citation]) -> Awaited {
        let awaiting = Detail::from(&self);
        let citing =
            || earlier.iter().filter(|citation| citation.detail == awaiting).map(|citation| citation.pull).collect();
        Awaited { landed: Some(self.landed.clone().unwrap_or_else(citing)), ..self }
    }

    fn churned(self, pull: PullNumber) -> Awaited {
        let churn: BTreeSet<PullNumber> = self.churn.iter().copied().chain([pull]).collect();
        Awaited { churn: churn.into_iter().collect(), ..self }
    }

    fn closed(&self, citation: &Citation) -> Option<&Awaited> {
        self.landed.iter().flatten().all(|before| *before != citation.pull).then_some(self)
    }
}

impl From<&Awaited> for Detail {
    fn from(awaited: &Awaited) -> Detail {
        Detail::new(awaited.project.clone(), awaited.detail)
    }
}

impl Enters<Queue> for Awaited {
    fn entered(self, queue: Queue) -> Queue {
        queue.placed(Detail::from(&self), self)
    }
}

impl Enters<Queue> for Watched {
    fn entered(self, queue: Queue) -> Queue {
        queue.placed(self.0, self)
    }
}

impl Enters<Queue> for Escalated {
    fn entered(self, queue: Queue) -> Queue {
        queue.placed(Scope::from(&self), self)
    }
}

impl Enters<Queue> for Kept {
    fn entered(self, queue: Queue) -> Queue {
        queue.placed(self.path.clone(), self)
    }
}

impl Enters<Queue> for Ruling {
    fn entered(self, queue: Queue) -> Queue {
        queue.placed(Asked::from(&self), self)
    }
}

impl Enters<Queue> for Uninstalled {
    fn entered(self, queue: Queue) -> Queue {
        queue.placed(self.merged, self)
    }
}

impl From<&Escalated> for Scope {
    fn from(escalated: &Escalated) -> Scope {
        match (&escalated.at, &escalated.cause) {
            (Some(target), _) => Scope::Target(target.clone()),
            (None, Cause::Blocker(Blocker::Question(detail))) => Scope::Question(detail.clone()),
            (None, Cause::Churn(churn)) => Scope::Churn(churn.area.clone()),
            (
                None,
                Cause::Blocked
                | Cause::Blocker(Blocker::Design(_) | Blocker::Infrastructure)
                | Cause::Repeated(_)
                | Cause::Rerun(_)
                | Cause::Cancelled(_)
                | Cause::Conflicting
                | Cause::Missed(_),
            ) => Scope::Directory(escalated.from.clone()),
        }
    }
}

impl From<&Ruling> for Asked {
    fn from(ruling: &Ruling) -> Asked {
        Asked { asked: ruling.asked.clone(), ruled: ruling.ruled.clone() }
    }
}

impl Scope {
    fn landed(listed: &Listed) -> [Scope; 2] {
        let branch = BranchName(listed.branch.to_string());
        [Scope::Target(Target::Pull(listed.number)), Scope::Target(Target::Branch(branch))]
    }
}

impl From<reconcile::Cause> for Cause {
    fn from(cause: reconcile::Cause) -> Cause {
        match cause {
            reconcile::Cause::Repeated(workflow) => Cause::Repeated(workflow),
            reconcile::Cause::Rerun(workflow) => Cause::Rerun(workflow),
            reconcile::Cause::Cancelled(workflow) => Cause::Cancelled(workflow),
            reconcile::Cause::Conflicting => Cause::Conflicting,
        }
    }
}
