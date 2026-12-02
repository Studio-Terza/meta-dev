use std::fmt;
use std::num::NonZeroU32;
use std::ops::Not;
use std::path::PathBuf;

use design_messages::{CheckName, PullNumber};
use file_ports::Kind;
use gh_ports::{Listed, PullState};
use grammar::Grammar;
use grammar::detail::Cited;
use grammar::spec_line::SpecLine;
use newtype::{Checked, CheckedDeserialize, Deserialize, Display, Newtype, Ours, Serialize, Wrapping};

use super::place::Given;
use super::words::Line;

#[derive(Clone, Debug, Default, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
pub struct Queue {
    #[serde(default, rename = "item", skip_serializing_if = "Vec::is_empty")]
    items: Vec<Item>,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Item {
    Spec(Detail),
    Pull(PullNumber),
    Escalation(Escalated),
    Worktree(Kept),
    Ruling(Ruling),
    Uninstalled(Uninstalled),
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
pub struct Uninstalled {
    merged: PullNumber,
    step: InstallStep,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    said: Option<Complaint>,
}

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Complaint(String);

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq)]
pub struct WorkDirectory(PathBuf);

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq)]
pub struct BranchName(String);

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq)]
pub struct Segment(String);

#[derive(Newtype, Deserialize, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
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

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Target {
    Pull(PullNumber),
    Branch(BranchName),
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Cause {
    Blocked,
    Blocker(Blocker),
    RepeatFailure(CheckName),
    GatedRerun(CheckName),
    Unread(UnreadStep),
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Blocker {
    Design(Function),
    Question(Detail),
    Infrastructure,
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
#[serde(transparent)]
pub struct Function(Vec<Segment>);

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize, Ours, PartialEq, Eq)]
pub struct Detail {
    project: Project,
    detail: DetailNumber,
}

#[derive(Newtype, CheckedDeserialize, Serialize, Display, Clone, Debug, PartialEq, Eq)]
#[newtype(checked)]
pub struct Project(String);

#[derive(Debug, thiserror::Error)]
#[error("a project is named in lowercase letters, digits and hyphens")]
pub struct Unprojected;

#[derive(strum::Display, serde::Deserialize, serde::Serialize, Ours, Clone, Copy, Debug, PartialEq, Eq)]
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
    Worktrees,
    Status,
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

#[derive(Newtype, CheckedDeserialize, Serialize, Clone, Debug, PartialEq, Eq)]
#[newtype(checked)]
pub struct MessageRef(String);

#[derive(Debug, thiserror::Error)]
#[error("a message id is eight or more hexadecimal digits")]
pub struct Unreferenced;

pub trait Named {
    fn spec(&self, cited: &Detail) -> Option<Line>;

    fn owner(&self, message: &MessageRef) -> Option<Line>;
}

#[derive(Debug)]
pub struct Shown<'shown, N: Named> {
    item: &'shown Item,
    landed: &'shown [Listed],
    named: &'shown N,
}

#[derive(Clone, Copy, Debug)]
struct Closed;

impl Queue {
    pub fn items(&self) -> &[Item] {
        &self.items
    }

    #[must_use]
    pub fn with(self, item: Item) -> Queue {
        Queue { items: self.items.into_iter().chain([item]).collect() }
    }

    #[must_use]
    pub fn drained(self, landed: &[Listed], kind: impl Fn(&Given) -> Kind) -> Queue {
        Queue { items: self.items.into_iter().filter(|item| item.closed(landed, &kind).is_none()).collect() }
    }

    #[must_use]
    pub fn cleared(self, passed: &[Target]) -> Queue {
        let open = |item: &Item| match item {
            Item::Escalation(Escalated { at: Some(target), .. }) => passed.contains(target).not(),
            Item::Escalation(Escalated { at: None, .. })
            | Item::Spec(_)
            | Item::Pull(_)
            | Item::Worktree(_)
            | Item::Ruling(_)
            | Item::Uninstalled(_) => true,
        };
        Queue { items: self.items.into_iter().filter(open).collect() }
    }

    #[must_use]
    pub fn installed(self) -> Queue {
        Queue { items: self.items.into_iter().filter(|item| matches!(item, Item::Uninstalled(_)).not()).collect() }
    }
}

impl Item {
    pub fn escalated(at: Option<Target>, cause: Cause, from: &Given) -> Item {
        Item::Escalation(Escalated { at, cause, from: WorkDirectory(from.inner().clone()) })
    }

    pub fn kept(path: &Given, held: Held, merged: PullNumber) -> Item {
        Item::Worktree(Kept { path: WorkDirectory(path.inner().clone()), held, merged })
    }

    pub fn uninstalled(merged: PullNumber, step: InstallStep, said: Option<Complaint>) -> Item {
        Item::Uninstalled(Uninstalled { merged, step, said })
    }

    pub fn shown<'shown, N: Named>(&'shown self, landed: &'shown [Listed], named: &'shown N) -> Shown<'shown, N> {
        Shown { item: self, landed, named }
    }

    fn closed(&self, landed: &[Listed], kind: impl Fn(&Given) -> Kind) -> Option<Closed> {
        match self {
            Item::Spec(cited) => landed.iter().find_map(|listed| Closed::merged(listed, cited)),
            Item::Pull(pull) | Item::Escalation(Escalated { at: Some(Target::Pull(pull)), .. }) => {
                landed.iter().find(|listed| listed.number() == *pull).and_then(Closed::settled)
            }
            Item::Escalation(Escalated { at: Some(Target::Branch(branch)), .. }) => {
                landed.iter().find_map(|listed| listed.headed(&branch.0)).and_then(Closed::settled)
            }
            Item::Escalation(Escalated { at: None, from: path, .. }) | Item::Worktree(Kept { path, .. }) => {
                (kind(&Given::new(path.0.clone())) == Kind::Missing).then_some(Closed)
            }
            Item::Ruling(Ruling { ruled, .. }) => ruled.as_ref().map(|_ruled| Closed),
            Item::Uninstalled(_) => None,
        }
    }
}

impl Closed {
    fn settled(listed: &Listed) -> Option<Closed> {
        match listed.state() {
            PullState::Merged | PullState::Closed => Some(Closed),
            PullState::Open => None,
        }
    }

    fn merged(listed: &Listed, wanted: &Detail) -> Option<Closed> {
        let first = listed.summary()?;
        let line = SpecLine::read(&first)?;
        let found = line.cited().iter().copied().map(Detail::from).find(|landed| landed == wanted);
        found.and((listed.state() == PullState::Merged).then_some(Closed))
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

    pub fn detail(&self) -> DetailNumber {
        self.detail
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
        let Shown { item, landed, named } = self;
        match item {
            Item::Spec(cited) => {
                let line = named.spec(cited).unwrap_or_else(|| Line::new(cited.to_string()));
                write!(formatter, "- {cited} {line} (closes when its pull request merges)")
            }
            Item::Pull(pull) => {
                write!(formatter, "- {} (closes when it merges or closes)", Self::titled(landed, *pull))
            }
            Item::Escalation(Escalated { at, cause, from }) => {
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
                write!(formatter, ", from {} (closes when {closes})", from.0.display())
            }
            Item::Worktree(Kept { path, held, merged }) => write!(
                formatter,
                "- worktree {} kept ({held}) after {} merged (closes when it is removed)",
                path.0.display(),
                Self::titled(landed, *merged)
            ),
            Item::Ruling(Ruling { asked, .. }) => {
                let said = named.owner(asked).map_or_else(String::new, |text| format!(": \"{text}\""));
                write!(
                    formatter,
                    "- owner ruling asked in {}{said} (closes when ruling.ruled names the answer)",
                    asked.0
                )
            }
            Item::Uninstalled(Uninstalled { merged, step, said }) => {
                let told = said.as_ref().map_or_default(|text| format!(", saying {:?}", text.0));
                write!(
                    formatter,
                    "- design not installed after {} merged: the {step} step failed{told} (closes when a later merge \
                     installs)",
                    Self::titled(landed, *merged)
                )
            }
        }
    }
}
