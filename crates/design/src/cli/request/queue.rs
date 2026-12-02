use std::collections::BTreeMap;
use std::fmt;
use std::num::NonZeroU32;
use std::path::{Path, PathBuf};

use design_messages::{CheckName, PullNumber};
use file_ports::Kind;
use grammar::Grammar;
use grammar::detail::Cited;
use grammar::lines::Lines;
use grammar::spec_line::SpecLine;
use machine::{Absent, Edge, Holds, Keyed, Place};
use newtype::{Checked, CheckedDeserialize, Deserialize, Newtype, Ours, Serialize};

#[derive(Clone, Debug, Default, Keyed, Ours, PartialEq, Eq)]
#[keyed(list = "item")]
pub struct Queue {
    #[keyed(tag = "spec")]
    specs: BTreeMap<Detail, Awaited>,
    #[keyed(tag = "pull")]
    pulls: BTreeMap<PullNumber, Watched>,
    #[keyed(tag = "escalation")]
    escalations: BTreeMap<Raised, Escalated>,
    #[keyed(tag = "worktree")]
    worktrees: BTreeMap<WorkDirectory, Kept>,
    #[keyed(tag = "ruling")]
    rulings: BTreeMap<Asked, Ruling>,
    #[keyed(tag = "uninstalled")]
    uninstalled: BTreeMap<PullNumber, Uninstalled>,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
#[serde(transparent)]
pub struct Awaited(Detail);

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
#[serde(transparent)]
pub struct Watched(PullNumber);

#[derive(Clone, Debug, Ours, PartialEq, Eq, PartialOrd, Ord)]
pub struct Raised {
    at: Option<Target>,
    cause: Cause,
    from: WorkDirectory,
}

#[derive(Clone, Debug, Ours, PartialEq, Eq, PartialOrd, Ord)]
pub struct Asked {
    asked: MessageRef,
    ruled: Option<MessageRef>,
}

#[derive(Clone, Copy, Debug)]
pub struct Cleared;

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
pub struct Uninstalled {
    merged: PullNumber,
    step: InstallStep,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    said: Option<Complaint>,
}

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Complaint(String);

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct WorkDirectory(PathBuf);

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct BranchName(String);

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Segment(String);

#[derive(Newtype, Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DetailNumber(NonZeroU32);

#[derive(strum::Display, serde::Deserialize, serde::Serialize, Ours, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "kebab-case")]
#[serde(rename_all = "kebab-case")]
pub enum InstallStep {
    Unplaced,
    Fetch,
    Checkout,
    Build,
    Unchecked,
    Hooks,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
pub struct Escalated {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    at: Option<Target>,
    cause: Cause,
    from: WorkDirectory,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum Target {
    Pull(PullNumber),
    Branch(BranchName),
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum Cause {
    Blocked,
    Blocker(Blocker),
    RepeatFailure(CheckName),
    GatedRerun(CheckName),
    Unread(UnreadStep),
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "kebab-case")]
pub enum Blocker {
    Design(Function),
    Question(Detail),
    Infrastructure,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq, PartialOrd, Ord)]
#[serde(transparent)]
pub struct Function(Vec<Segment>);

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq, PartialOrd, Ord)]
pub struct Detail {
    project: Project,
    detail: DetailNumber,
}

#[derive(Newtype, CheckedDeserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[newtype(checked)]
pub struct Project(String);

#[derive(Debug, thiserror::Error)]
#[error("a project is named in lowercase letters, digits and hyphens")]
pub struct Unprojected;

#[derive(
    strum::Display, serde::Deserialize, serde::Serialize, Ours, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord,
)]
#[strum(serialize_all = "kebab-case")]
#[serde(rename_all = "kebab-case")]
pub enum UnreadStep {
    Ending,
    Head,
    Mergeable,
    Label,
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
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
pub struct Kept {
    path: WorkDirectory,
    held: Held,
    merged: PullNumber,
}

#[derive(strum::Display, serde::Deserialize, serde::Serialize, Ours, Clone, Copy, Debug, PartialEq, Eq)]
#[strum(serialize_all = "kebab-case")]
#[serde(rename_all = "kebab-case")]
pub enum Held {
    NoCheckout,
    Unviewed,
    Unlisted,
    Unstatused,
    Dirty,
    Unpushed,
    Unremoved,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
pub struct Ruling {
    asked: MessageRef,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    ruled: Option<MessageRef>,
}

#[derive(Newtype, CheckedDeserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[newtype(checked)]
pub struct MessageRef(String);

#[derive(Debug, serde::Deserialize)]
pub struct Landed {
    number: PullNumber,
    state: Settled,
    title: String,
    #[serde(rename = "headRefName")]
    branch: String,
    body: String,
}

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
enum Settled {
    #[serde(rename = "MERGED")]
    Merged,
    #[serde(rename = "CLOSED")]
    Closed,
    #[serde(rename = "OPEN")]
    Open,
}

#[derive(Debug, thiserror::Error)]
#[error("a message id is eight or more hexadecimal digits")]
pub struct Unreferenced;

pub trait Named {
    fn spec(&self, cited: &Detail) -> Option<String>;

    fn owner(&self, message: &str) -> Option<String>;
}

#[derive(Debug)]
pub struct Shown<'shown, N: Named> {
    queue: &'shown Queue,
    landed: &'shown [Landed],
    named: &'shown N,
}

#[derive(Clone, Copy, Debug)]
struct Closed;

impl Queue {
    pub fn open(&self) -> Option<&Queue> {
        Some(self).filter(|queue| **queue != Queue::default())
    }

    #[must_use]
    pub fn escalated(self, at: Option<Target>, cause: Cause, from: &Path) -> Queue {
        let escalated = Escalated { at, cause, from: WorkDirectory(from.to_path_buf()) };
        self.opened(Raised::from(&escalated), escalated)
    }

    #[must_use]
    pub fn kept(self, path: PathBuf, held: Held, merged: PullNumber) -> Queue {
        let kept = Kept { path: WorkDirectory(path), held, merged };
        self.opened(kept.path.clone(), kept)
    }

    #[must_use]
    pub fn uninstalled(self, merged: PullNumber, step: InstallStep, said: Option<String>) -> Queue {
        self.opened(merged, Uninstalled { merged, step, said: said.map(Complaint) })
    }

    #[must_use]
    pub fn drained(self, landed: &[Landed], kind: impl Fn(&Path) -> Kind) -> Queue {
        let cited = self.specs.keys().filter(|wanted| landed.iter().any(|pull| pull.merged(wanted).is_some()));
        let watched =
            self.pulls.keys().filter(|pull| Landed::settled(landed, |listed| listed.number == **pull).is_some());
        let raised = self.escalations.keys().filter(|raised| raised.closed(landed, &kind).is_some());
        let removed = self.worktrees.keys().filter(|path| kind(&path.0) == Kind::Missing);
        let ruled = self.rulings.keys().filter(|asked| asked.ruled.is_some());
        let closing = Closing {
            cited: cited.cloned().collect(),
            watched: watched.copied().collect(),
            raised: raised.cloned().collect(),
            removed: removed.cloned().collect(),
            ruled: ruled.cloned().collect(),
        };
        closing.closed(self)
    }

    #[must_use]
    pub fn cleared(self, passed: &[Target]) -> Queue {
        let reached = |raised: &&Raised| raised.at.as_ref().is_some_and(|target| passed.contains(target));
        let raised: Vec<Raised> = self.escalations.keys().filter(reached).cloned().collect();
        self.closed::<Escalated, Raised>(raised)
    }

    #[must_use]
    pub fn installed(self) -> Queue {
        let merged: Vec<PullNumber> = self.uninstalled.keys().copied().collect();
        self.closed::<Uninstalled, PullNumber>(merged)
    }

    pub fn shown<'shown, N: Named>(&'shown self, landed: &'shown [Landed], named: &'shown N) -> Shown<'shown, N> {
        Shown { queue: self, landed, named }
    }

    fn opened<S, K>(mut self, key: K, state: S) -> Queue
    where
        Absent: Edge<S, Next = S>,
        S: Place<Queue, K>,
    {
        let _opened = self.apply::<Absent, S, K>(key, state);
        self
    }

    fn closed<S, K>(self, keys: Vec<K>) -> Queue
    where
        Queue: Holds<S, K>,
        S: Edge<Cleared, Next = Absent>,
    {
        keys.into_iter().fold(self, |mut queue, key| {
            let _closed = queue.apply::<S, Cleared, K>(key, Cleared);
            queue
        })
    }
}

#[derive(Debug)]
struct Closing {
    cited: Vec<Detail>,
    watched: Vec<PullNumber>,
    raised: Vec<Raised>,
    removed: Vec<WorkDirectory>,
    ruled: Vec<Asked>,
}

impl Closing {
    fn closed(self, queue: Queue) -> Queue {
        let Closing { cited, watched, raised, removed, ruled } = self;
        queue
            .closed::<Awaited, Detail>(cited)
            .closed::<Watched, PullNumber>(watched)
            .closed::<Escalated, Raised>(raised)
            .closed::<Kept, WorkDirectory>(removed)
            .closed::<Ruling, Asked>(ruled)
    }
}

impl Raised {
    fn closed(&self, landed: &[Landed], kind: impl Fn(&Path) -> Kind) -> Option<Closed> {
        match &self.at {
            Some(Target::Pull(pull)) => Landed::settled(landed, |listed| listed.number == *pull).map(|_| Closed),
            Some(Target::Branch(branch)) => Landed::settled(landed, |listed| listed.branch == branch.0).map(|_| Closed),
            None => (kind(&self.from.0) == Kind::Missing).then_some(Closed),
        }
    }
}

impl Edge<Escalated> for Absent {
    type Next = Escalated;

    fn take(self, opened: Escalated) -> Escalated {
        opened
    }
}

impl Edge<Kept> for Absent {
    type Next = Kept;

    fn take(self, opened: Kept) -> Kept {
        opened
    }
}

impl Edge<Uninstalled> for Absent {
    type Next = Uninstalled;

    fn take(self, opened: Uninstalled) -> Uninstalled {
        opened
    }
}

impl Edge<Cleared> for Awaited {
    type Next = Absent;

    fn take(self, _: Cleared) -> Absent {
        Absent
    }
}

impl Edge<Cleared> for Watched {
    type Next = Absent;

    fn take(self, _: Cleared) -> Absent {
        Absent
    }
}

impl Edge<Cleared> for Escalated {
    type Next = Absent;

    fn take(self, _: Cleared) -> Absent {
        Absent
    }
}

impl Edge<Cleared> for Kept {
    type Next = Absent;

    fn take(self, _: Cleared) -> Absent {
        Absent
    }
}

impl Edge<Cleared> for Ruling {
    type Next = Absent;

    fn take(self, _: Cleared) -> Absent {
        Absent
    }
}

impl Edge<Cleared> for Uninstalled {
    type Next = Absent;

    fn take(self, _: Cleared) -> Absent {
        Absent
    }
}

impl From<&Awaited> for Detail {
    fn from(awaited: &Awaited) -> Detail {
        awaited.0.clone()
    }
}

impl From<&Watched> for PullNumber {
    fn from(watched: &Watched) -> PullNumber {
        watched.0
    }
}

impl From<&Escalated> for Raised {
    fn from(escalated: &Escalated) -> Raised {
        Raised { at: escalated.at.clone(), cause: escalated.cause.clone(), from: escalated.from.clone() }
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

impl Landed {
    fn settled(landed: &[Landed], wanted: impl Fn(&Landed) -> bool) -> Option<&Landed> {
        landed.iter().filter(|listed| wanted(listed)).find(|listed| listed.state != Settled::Open)
    }

    fn merged(&self, wanted: &Detail) -> Option<Closed> {
        let first = Lines::from(self.body.as_str()).into_iter().next()?;
        let line = SpecLine::read(&first)?;
        let found = line.cited().iter().copied().map(Detail::from).find(|landed| landed == wanted);
        found.and((self.state == Settled::Merged).then_some(Closed))
    }

    fn titled(landed: &[Landed], pull: PullNumber) -> String {
        let title = landed.iter().find(|listed| listed.number == pull).map(|listed| format!(" {}", listed.title));
        format!("#{pull}{}", title.unwrap_or_default())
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
    pub fn project(&self) -> &str {
        &self.project.0
    }

    pub fn detail(&self) -> NonZeroU32 {
        self.detail.0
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
            let line = named.spec(cited).unwrap_or_else(|| cited.to_string());
            writeln!(formatter, "- {cited} {line} (closes when its pull request merges)")
        })?;
        queue.pulls.keys().try_for_each(|pull| {
            writeln!(formatter, "- {} (closes when it merges or closes)", Landed::titled(landed, *pull))
        })?;
        queue.escalations.values().try_for_each(|Escalated { at, cause, from }| {
            write!(formatter, "- agent outcome: {cause}")?;
            match at {
                Some(Target::Pull(pull)) => write!(formatter, " on {}", Landed::titled(landed, *pull)),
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
                Landed::titled(landed, *merged)
            )
        })?;
        queue.rulings.keys().try_for_each(|Asked { asked, .. }| {
            let said = named.owner(&asked.0).map_or_else(String::new, |text| format!(": \"{text}\""));
            writeln!(formatter, "- owner ruling asked in {}{said} (closes when ruling.ruled names the answer)", asked.0)
        })?;
        queue.uninstalled.values().try_for_each(|Uninstalled { merged, step, said }| {
            let told = said.as_ref().map_or_default(|text| format!(", saying {:?}", text.0));
            writeln!(
                formatter,
                "- design not installed after {} merged: the {step} step failed{told} (closes when a later merge \
                 installs)",
                Landed::titled(landed, *merged)
            )
        })
    }
}
