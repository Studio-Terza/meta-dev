use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::num::NonZeroU32;

use file_ports::{Kind, Location, Text};
use gh_ports::{CheckName, Listed, Open, PullNumber, PullState, Workflow};
use grammar::Grammar;
use grammar::detail::{Cited, Delivery, Heading, Spec};
use grammar::spec_line::SpecLine;
use invariants::Ignoring;
use machine::{Absent, Edge, Keyed, Patch, Refusal};
use newtype::{Checked, CheckedDeserialize, Deserialize, Display, Newtype, Ours, Serialize, Wrapping};
use reconcile::Raised;
use toml_ports::Toml;

use super::ignored::Ignored;
use super::place::Given;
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
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Edge, Ours, PartialEq, Eq)]
#[edge(on = Cleared, to = Absent, by = Absent::closed)]
#[serde(transparent)]
pub(crate) struct Watched(PullNumber);

#[derive(Clone, Debug, Ours, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Scope {
    Target(Target),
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

#[derive(Newtype, Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct DetailNumber(NonZeroU32);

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
    RepeatFailure(CheckName),
    GatedRerun(CheckName),
    Unread(UnreadStep),
    Repeated(Workflow),
    Rerun(Workflow),
    Cancelled(Workflow),
    Conflicting,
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

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Detail {
    project: Project,
    detail: DetailNumber,
}

#[derive(Newtype, CheckedDeserialize, Serialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[newtype(checked)]
pub(crate) struct Project(String);

#[derive(Debug, thiserror::Error)]
#[error("a project is named in lowercase letters, digits and hyphens")]
pub(crate) struct Unprojected;

#[derive(
    strum::Display, serde::Deserialize, serde::Serialize, Ours, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord,
)]
#[strum(serialize_all = "kebab-case")]
#[serde(rename_all = "kebab-case")]
pub(crate) enum UnreadStep {
    Ending,
    Head,
    Mergeable,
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
    Runs,
    Attempt,
    Landed,
    Lacking,
    Worktrees,
    Status,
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

#[derive(Newtype, CheckedDeserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[newtype(checked)]
pub(crate) struct MessageRef(String);

#[derive(Debug, thiserror::Error)]
#[error("a message id is eight or more hexadecimal digits")]
pub(crate) struct Unreferenced;

pub(crate) trait Named {
    fn spec(&self, cited: &Detail) -> Option<Line>;

    fn owner(&self, message: &MessageRef) -> Option<Line>;
}

#[derive(Debug)]
pub(crate) struct Shown<'shown, N: Named> {
    queue: &'shown Queue,
    landed: &'shown [Listed],
    named: &'shown N,
}

impl Queue {
    pub fn heard(read: Result<Text, Refusal>) -> Result<Queue, Failure> {
        let text = read.ignoring(Ignored::Unqueued);
        text.map_or(Ok(Queue::default()), |queued| Toml::read(queued.read()).map_err(Failure::Unparsed))
    }

    pub fn escalation(at: Option<Target>, cause: Cause, from: &Given) -> QueuePatch {
        Queue::between(&Queue::default(), &Queue::default().escalated(at, cause, from))
    }

    pub fn raising(raised: &[Raised], from: &Given) -> QueuePatch {
        let escalated = raised.iter().fold(Queue::default(), |queue, fresh| {
            queue.escalated(Some(Target::Pull(fresh.pull)), Cause::from(fresh.cause), from)
        });
        Queue::between(&Queue::default(), &escalated)
    }

    pub fn raised(&self) -> Vec<PullNumber> {
        self.escalations
            .keys()
            .filter_map(|scope| match scope {
                Scope::Target(Target::Pull(pull)) => Some(*pull),
                Scope::Target(Target::Branch(_)) | Scope::Directory(_) => None,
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
    pub fn kept(self, path: &Given, held: Held, merged: PullNumber) -> Queue {
        let kept = Kept { path: WorkDirectory(path.inner().clone()), held, merged };
        self.opened(kept.path.clone(), kept)
    }

    #[must_use]
    pub fn uninstalled(self, merged: PullNumber, step: InstallStep, said: Option<Complaint>) -> Queue {
        self.opened(merged, Uninstalled { merged, step, said })
    }

    #[must_use]
    pub fn drained(self, landed: &[Listed], merging: Option<PullNumber>, kind: impl Fn(&Given) -> Kind) -> Queue {
        let settled: Vec<&Listed> = landed.iter().filter(|listed| listed.state() != PullState::Open).collect();
        let citing: Vec<Citation> = settled
            .iter()
            .flat_map(|listed| {
                Detail::cited(listed).into_iter().map(|detail| Citation { detail, pull: listed.number() })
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

    pub fn holding(&self, open: &Open) -> Option<PullNumber> {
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

    pub fn shown<'shown, N: Named>(&'shown self, landed: &'shown [Listed], named: &'shown N) -> Shown<'shown, N> {
        Shown { queue: self, landed, named }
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
        keys.into_iter().fold(self, |mut queue, key| {
            let _closed = Keyed::<S, K>::apply(&mut queue, key, Cleared);
            queue
        })
    }
}

#[derive(Clone, Debug)]
struct Citation {
    detail: Detail,
    pull: PullNumber,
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
            Scope::Target(_) => None,
        }
    }
}

impl Awaited {
    fn seen(self, earlier: &[Citation]) -> Awaited {
        let awaiting = Detail::from(&self);
        let citing =
            || earlier.iter().filter(|citation| citation.detail == awaiting).map(|citation| citation.pull).collect();
        let Awaited { project, detail, landed } = self;
        Awaited { project, detail, landed: Some(landed.unwrap_or_else(citing)) }
    }

    fn closed(&self, citation: &Citation) -> Option<Detail> {
        let new = self.landed.iter().flatten().all(|before| *before != citation.pull);
        new.then(|| citation.detail.clone())
    }
}

impl From<&Awaited> for Detail {
    fn from(awaited: &Awaited) -> Detail {
        Detail { project: awaited.project.clone(), detail: awaited.detail }
    }
}

impl From<&Watched> for PullNumber {
    fn from(watched: &Watched) -> PullNumber {
        watched.0
    }
}

impl From<&Escalated> for Scope {
    fn from(escalated: &Escalated) -> Scope {
        escalated.at.clone().map_or_else(|| Scope::Directory(escalated.from.clone()), Scope::Target)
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
    fn cited(listed: &Listed) -> Vec<Detail> {
        let merged = Some(listed).filter(|landed| landed.state() == PullState::Merged);
        let first = merged.and_then(Listed::summary);
        let line = first.as_deref().and_then(SpecLine::read);
        let complete = |cited: &&Cited<'_>| cited.delivery() == Delivery::Complete;
        line.map_or_default(|read| read.cited().iter().filter(complete).copied().map(Detail::from).collect())
    }
}

impl Scope {
    fn landed(listed: &Listed) -> [Scope; 2] {
        let branch = BranchName(listed.headed().as_ref().to_owned());
        [Scope::Target(Target::Pull(listed.number())), Scope::Target(Target::Branch(branch))]
    }
}

impl<N: Named> Shown<'_, N> {
    fn titled(landed: &[Listed], pull: PullNumber) -> Line {
        let title = landed.iter().find(|listed| listed.number() == pull).map(|listed| format!(" {}", listed.title()));
        Line::new(format!("#{pull}{}", title.unwrap_or_default()))
    }
}

impl MessageRef {
    const SHORTEST: usize = 8;
}

impl Checked for MessageRef {
    type Error = Unreferenced;

    fn checked(text: &String) -> Result<&String, Unreferenced> {
        let hexadecimal = text.chars().all(|letter| letter.is_ascii_hexdigit());
        (hexadecimal && text.len() >= MessageRef::SHORTEST).then_some(text).ok_or(Unreferenced)
    }
}

impl fmt::Display for Cause {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Cause::Blocked => formatter.write_str("blocked"),
            Cause::Blocker(Blocker::Design(function)) => {
                let segments: Vec<&str> = function.0.iter().map(|segment| segment.0.as_str()).collect();
                write!(formatter, "blocked on a design call on {}", segments.join(Function::JOINER))
            }
            Cause::Blocker(Blocker::Question(asked)) => write!(formatter, "blocked on a question on {asked}"),
            Cause::Blocker(Blocker::Infrastructure) => formatter.write_str("blocked on CI infrastructure"),
            Cause::RepeatFailure(check) => write!(formatter, "repeat failure of {check}"),
            Cause::GatedRerun(check) => write!(formatter, "green only on a rerun after {check} failed a gate"),
            Cause::Unread(step) => write!(formatter, "unread {step}"),
            Cause::Repeated(workflow) => write!(formatter, "{workflow} failed on this head and on the one before"),
            Cause::Rerun(workflow) => write!(formatter, "{workflow} green only on a rerun"),
            Cause::Cancelled(workflow) => write!(formatter, "{workflow} cancelled on the current head"),
            Cause::Conflicting => formatter.write_str("conflicting with main"),
        }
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

impl Function {
    const JOINER: &'static str = "::";
}

impl Checked for Project {
    type Error = Unprojected;

    fn checked(text: &String) -> Result<&String, Unprojected> {
        let spelled =
            text.chars().all(|letter| letter.is_ascii_lowercase() || letter.is_ascii_digit() || letter == '-');
        (spelled && !text.is_empty()).then_some(text).ok_or(Unprojected)
    }
}

impl Detail {
    pub fn project(&self) -> &Project {
        &self.project
    }

    pub fn titled(&self, spec: &Text) -> Option<Heading> {
        Spec::read(spec.read()).ignoring(Ignored::Untitled)?.heading(self.detail.into_inner()).cloned()
    }
}

impl From<Cited<'_>> for Detail {
    fn from(cited: Cited<'_>) -> Detail {
        Detail { project: Project(cited.project().to_owned()), detail: DetailNumber(cited.detail()) }
    }
}

impl fmt::Display for Detail {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}#D{}", self.project.0, self.detail.0)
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

impl fmt::Display for Target {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Target::Pull(pull) => write!(formatter, "#{pull}"),
            Target::Branch(branch) => formatter.write_str(&branch.0),
        }
    }
}

impl<N: Named> fmt::Display for Shown<'_, N> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Shown { queue, landed, named } = self;
        queue.specs.keys().try_for_each(|cited| {
            let line = named.spec(cited).unwrap_or_else(|| Line::new(cited.to_string()));
            writeln!(formatter, "- {cited} {line} (closes when its pull request merges)")
        })?;
        queue.pulls.keys().try_for_each(|pull| {
            writeln!(formatter, "- {} (closes when it merges or closes)", Self::titled(landed, *pull))
        })?;
        queue.escalations.values().try_for_each(|Escalated { at, cause, from }| {
            write!(formatter, "- agent outcome: {cause}")?;
            match at {
                Some(Target::Pull(pull)) => write!(formatter, " on {}", Self::titled(landed, *pull)),
                Some(Target::Branch(branch)) => write!(formatter, " on {}", branch.0),
                None => Ok(()),
            }?;
            let closes = at.as_ref().map_or_else(
                || format!("{} is removed", from.0.display()),
                |target| format!("a DONE on {target} passes, or it merges or closes"),
            );
            writeln!(formatter, ", from {} (closes when {closes})", from.0.display())
        })?;
        queue.worktrees.values().try_for_each(|Kept { path, held, merged }| {
            writeln!(
                formatter,
                "- worktree {} kept ({held}) after {} merged (closes when it is removed)",
                path.0.display(),
                Self::titled(landed, *merged)
            )
        })?;
        queue.rulings.keys().try_for_each(|Asked { asked, .. }| {
            let said = named.owner(asked).map_or_else(String::new, |text| format!(": \"{text}\""));
            writeln!(formatter, "- owner ruling asked in {}{said} (closes when ruling.ruled names the answer)", asked.0)
        })?;
        queue.uninstalled.values().try_for_each(|Uninstalled { merged, step, said }| {
            let told = said.as_ref().map_or_default(|text| format!(", saying {:?}", text.0));
            writeln!(
                formatter,
                "- design not installed after {} merged: the {step} step failed{told} (closes when a later install \
                 succeeds, on a merge or by hand with `design hook --install`)",
                Self::titled(landed, *merged)
            )
        })
    }
}
