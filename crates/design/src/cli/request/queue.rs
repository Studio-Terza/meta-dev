use std::collections::{BTreeMap, BTreeSet};
use std::marker::PhantomData;

use file_ports::{Kind, Location, Text};
use gh_ports::{Listed, Open as OpenPull, PullNumber, PullState, Workflow};
use grammar::Grammar;
use grammar::detail::{Cited, Delivery};
use grammar::spec_line::SpecLine;
use invariants::Ignoring;
use json_derive::Ours;
use machine::{Absent, Edge, Keyed, Patch, Refusal};
use machine_derive::{Edge, Keyed, Patch};
use newtype::Wrapping;
use newtype_derive::{Deserialize, Newtype, Serialize};
use pipeline::{Frontier, Stepping, Walk, Walked};
use reconcile::Raised;
use toml_ports::Toml;

use super::bars::Misses;
pub(crate) use super::cited::{Detail, DetailNumber, MessageRef, Project};
use super::ignored::Ignored;
use super::place::Given;
use super::spec::{Entry, Heading, Lane, Missed, Spec};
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
    worktrees: BTreeMap<WorkDirectory, Kept>,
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
    Directory(WorkDirectory),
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
pub(crate) struct WorkDirectory(Location);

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
    from: WorkDirectory,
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
    Unread(UnreadStep),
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
    pub pull: PullNumber,
    pub area: Detail,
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

#[derive(
    strum::Display, serde::Deserialize, serde::Serialize, Ours, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord,
)]
#[strum(serialize_all = "kebab-case")]
#[serde(rename_all = "kebab-case")]
pub(crate) enum UnreadStep {
    Ending,
    Head,
    Dispatch,
    Overdue,
    Checks,
    NoCheckout,
    NoSpecs,
    Remote,
    Commits,
    Spec,
    Detail,
    Open,
    Worktrees,
    Status,
    Unscheduled,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Edge, Ours, PartialEq, Eq)]
#[edge(from = Absent, on = Kept, by = Absent::opened)]
#[edge(on = Cleared, to = Absent, by = Absent::closed)]
pub(crate) struct Kept {
    path: WorkDirectory,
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

impl Queue {
    pub fn heard(read: Result<Text, Refusal>) -> Result<Queue, Failure> {
        let text = read.ignoring(Ignored::Unqueued);
        text.map_or(Ok(Queue::default()), |queued| Toml::read(queued.read()).map_err(Failure::Unparsed))
    }

    pub fn escalation(at: Option<Target>, cause: Cause, from: &Given) -> QueuePatch {
        Queue::between(&Queue::default(), &Queue::default().escalated(at, cause, from))
    }

    pub fn raising(&self, raised: &[Raised], missed: &[Misses], churned: &[Churned], from: &Given) -> QueuePatch {
        let fresh = raised.iter().map(|each| Raising { at: Target::Pull(each.pull), cause: Cause::from(each.cause) });
        let barred = missed
            .iter()
            .map(|misses| Raising { at: Target::Pull(misses.pull), cause: Cause::Missed(misses.missed.clone()) });
        let escalating = Escalating { queue: self.clone(), from };
        let escalated = Walk::stepped(escalating, fresh.chain(barred)).queue;
        let churning = Churning { queue: escalated, from };
        Queue::between(self, &Walk::stepped(churning, churned.iter().cloned()).queue)
    }

    pub fn awaiting(&self, detail: &Detail) -> Option<&Detail> {
        self.specs.get_key_value(detail).map(|(awaited, _spec)| awaited)
    }

    pub fn raised(&self) -> Vec<PullNumber> {
        self.escalations
            .keys()
            .filter_map(|scope| match scope {
                Scope::Target(Target::Pull(pull)) => Some(*pull),
                Scope::Target(Target::Branch(_)) | Scope::Question(_) | Scope::Churn(_) | Scope::Directory(_) => None,
            })
            .collect()
    }

    pub fn clearing(passed: &[Target]) -> QueuePatch {
        let escalations = passed.iter().map(|target| (Scope::Target(target.clone()), None)).collect();
        QueuePatch { escalations, ..QueuePatch::default() }
    }

    pub fn directories(&self) -> Vec<Given> {
        let escalated = self.escalations.keys().filter_map(Scope::directory);
        let directories: BTreeSet<Given> =
            escalated.chain(self.worktrees.keys()).map(|path| Given::new(path.0.clone())).collect();
        directories.into_iter().collect()
    }

    pub fn specs(&self, folder: &Given) -> Vec<Given> {
        let files: BTreeSet<Given> = self.specs.keys().map(|cited| folder.spec(cited.project())).collect();
        files.into_iter().collect()
    }

    pub fn open(&self) -> Option<&Queue> {
        Some(self).filter(|queue| **queue != Queue::default())
    }

    #[must_use]
    pub fn escalated(self, at: Option<Target>, cause: Cause, from: &Given) -> Queue {
        let escalated = Escalated { at, cause, from: WorkDirectory(from.inner().clone()) };
        self.opened(Scope::from(&escalated), escalated)
    }

    #[must_use]
    pub fn drained(self, landed: &[Listed], merging: Option<PullNumber>, kind: impl Fn(&Given) -> Kind) -> Queue {
        let settled: Vec<&Listed> = landed.iter().filter(|listed| listed.state() != PullState::Open).collect();
        let citing: Vec<Citation> = settled
            .iter()
            .flat_map(|listed| {
                Detail::delivered(listed, &[Delivery::Complete])
                    .into_iter()
                    .map(|detail| Citation { detail, pull: listed.number() })
            })
            .collect();
        let earlier: Vec<Citation> = citing.iter().filter(|citation| Some(citation.pull) != merging).cloned().collect();
        let specs = self.specs.into_iter().map(|(detail, awaited)| (detail, awaited.seen(&earlier))).collect();
        let queue = Queue { specs, ..self };
        let closed =
            |citation: &Citation| queue.specs.get(&citation.detail).and_then(|awaited| awaited.closed(citation));
        let gone = |path: &WorkDirectory| kind(&Given::new(path.0.clone())) == Kind::Missing;
        let stranded = queue.escalations.keys().filter(|scope| scope.directory().is_some_and(gone));
        let closing = Closing {
            cited: citing.iter().filter_map(closed).collect(),
            watched: settled.iter().map(|listed| listed.number()).collect(),
            scoped: settled.iter().flat_map(|listed| Scope::landed(listed)).chain(stranded.cloned()).collect(),
            removed: queue.worktrees.keys().filter(|path| gone(path)).cloned().collect(),
            ruled: queue.rulings.keys().filter(|asked| asked.ruled.is_some()).cloned().collect(),
        };
        closing.closed(queue)
    }

    pub fn holding(&self, open: &OpenPull) -> Option<PullNumber> {
        let summary = open.summary();
        let line = summary.as_deref().and_then(SpecLine::read)?;
        let asked = |detail: Detail| {
            let question = Cause::Blocker(Blocker::Question(detail));
            self.escalations.values().any(|escalated| escalated.cause == question)
        };
        line.cited().iter().copied().map(Detail::from).any(asked).then_some(open.number())
    }

    #[must_use]
    pub fn installed(self) -> Queue {
        let merged: Vec<PullNumber> = self.uninstalled.keys().copied().collect();
        self.closed::<Uninstalled, PullNumber>(merged)
    }

    pub fn unblocked(&self) -> Option<Detail> {
        let asked = |detail: &Detail| self.escalations.keys().any(|scope| *scope == Scope::Question(detail.clone()));
        self.specs.keys().find(|detail| !asked(detail)).cloned()
    }

    pub fn next(&self, specs: &[Spec], landed: &[Listed]) -> Option<Detail> {
        let kind = |detail: &Detail| detail.entry(specs).map(Entry::lane);
        let merged = landed.iter().filter(|listed| listed.state() == PullState::Merged);
        let last = merged.max_by_key(|listed| listed.number()).and_then(|listed| {
            Detail::delivered(listed, &[Delivery::Complete, Delivery::Partial]).iter().find_map(kind)
        });
        let ready: Vec<(&Detail, Lane)> = self
            .specs
            .keys()
            .filter_map(|detail| {
                let spec = specs.iter().find(|spec| spec.project() == detail.project())?;
                let entry = spec.entry(detail)?.ready(spec)?;
                Some((detail, entry.lane()))
            })
            .collect();
        let lanes: Vec<Lane> = ready.iter().map(|(_detail, lane)| *lane).collect();
        let turn = Lane::turn(last, &lanes)?;
        ready.into_iter().find(|(_detail, lane)| *lane == turn).map(|(detail, _lane)| detail.clone())
    }

    pub fn listed(&self, landed: &[Listed], named: &impl Named) -> Vec<Open> {
        let titled = |pull: &PullNumber| {
            landed.iter().find(|listed| listed.number() == *pull).map(|listed| Line::new(listed.title().to_owned()))
        };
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

    fn opened<S, K>(mut self, key: K, state: S) -> Queue
    where
        Absent: Edge<S, Next = S>,
        Queue: Keyed<S, K>,
    {
        let _opened = Keyed::<Absent, K>::apply(&mut self, key, state);
        self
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
                let _closed = Keyed::<State, Key>::apply(&mut self.queue, key, Cleared);
                Walked::Going(self)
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

#[derive(Debug)]
struct Churning<'given> {
    queue: Queue,
    from: &'given Given,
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
    from: &'given Given,
}

#[derive(Debug)]
struct Raising {
    at: Target,
    cause: Cause,
}

#[derive(Debug)]
struct Closing {
    cited: Vec<Detail>,
    watched: Vec<PullNumber>,
    scoped: Vec<Scope>,
    removed: Vec<WorkDirectory>,
    ruled: Vec<Asked>,
}

impl Closing {
    fn closed(self, queue: Queue) -> Queue {
        let Closing { cited, watched, scoped, removed, ruled } = self;
        queue
            .closed::<Awaited, Detail>(cited)
            .closed::<Watched, PullNumber>(watched)
            .closed::<Escalated, Scope>(scoped)
            .closed::<Kept, WorkDirectory>(removed)
            .closed::<Ruling, Asked>(ruled)
    }
}

impl Scope {
    fn directory(&self) -> Option<&WorkDirectory> {
        match self {
            Scope::Directory(path) => Some(path),
            Scope::Target(_) | Scope::Question(_) | Scope::Churn(_) => None,
        }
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

    fn closed(&self, citation: &Citation) -> Option<Detail> {
        let new = self.landed.iter().flatten().all(|before| *before != citation.pull);
        new.then(|| citation.detail.clone())
    }
}

impl From<&Awaited> for Detail {
    fn from(awaited: &Awaited) -> Detail {
        Detail::new(awaited.project.clone(), awaited.detail)
    }
}

impl From<&Watched> for PullNumber {
    fn from(watched: &Watched) -> PullNumber {
        watched.0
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
                | Cause::Unread(_)
                | Cause::Repeated(_)
                | Cause::Rerun(_)
                | Cause::Cancelled(_)
                | Cause::Conflicting
                | Cause::Missed(_),
            ) => Scope::Directory(escalated.from.clone()),
        }
    }
}

impl From<&Kept> for WorkDirectory {
    fn from(kept: &Kept) -> WorkDirectory {
        kept.path.clone()
    }
}

impl From<&Ruling> for Asked {
    fn from(ruling: &Ruling) -> Asked {
        Asked { asked: ruling.asked.clone(), ruled: ruling.ruled.clone() }
    }
}

impl From<&Uninstalled> for PullNumber {
    fn from(uninstalled: &Uninstalled) -> PullNumber {
        uninstalled.merged
    }
}

impl Detail {
    fn delivered(listed: &Listed, deliveries: &[Delivery]) -> Vec<Detail> {
        let merged = Some(listed).filter(|landed| landed.state() == PullState::Merged);
        let first = merged.and_then(Listed::summary);
        let line = first.as_deref().and_then(SpecLine::read);
        let kept = |cited: &&Cited<'_>| deliveries.contains(&cited.delivery());
        line.map_or_default(|read| read.cited().iter().filter(kept).copied().map(Detail::from).collect())
    }
}

impl Scope {
    fn landed(listed: &Listed) -> [Scope; 2] {
        let branch = BranchName(listed.headed().as_ref().to_owned());
        [Scope::Target(Target::Pull(listed.number())), Scope::Target(Target::Branch(branch))]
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

impl Detail {
    pub fn titled(&self, spec: &Text) -> Result<Heading, UnreadStep> {
        let read = Toml::read::<Spec>(spec.read()).ignoring(Ignored::Untitled).ok_or(UnreadStep::Spec)?;
        let entry = read.entry(self).ok_or(UnreadStep::Detail)?;
        entry.open().map(|open| open.title().clone()).ok_or(UnreadStep::Unscheduled)
    }

    fn entry<'spec>(&self, specs: &'spec [Spec]) -> Option<&'spec Entry> {
        specs.iter().find_map(|spec| spec.entry(self))
    }

    pub fn heading<'spec>(&self, specs: &'spec [Spec]) -> Option<&'spec Heading> {
        self.entry(specs).map(Entry::title)
    }
}

impl From<grammar::report::Cause<'_>> for Blocker {
    fn from(cause: grammar::report::Cause<'_>) -> Blocker {
        match cause {
            grammar::report::Cause::Design(function) => Blocker::Design(Function(
                function.segments().into_iter().map(|named| Segment(named.to_owned())).collect(),
            )),
            grammar::report::Cause::Question(cited) => Blocker::Question(Detail::from(cited)),
            grammar::report::Cause::Infrastructure => Blocker::Infrastructure,
        }
    }
}
