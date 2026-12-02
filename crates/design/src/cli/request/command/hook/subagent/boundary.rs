use std::fmt;
use std::num::{NonZeroU32, NonZeroU64};
use std::path::{Path, PathBuf};

use design_messages::{AgentId, CheckName, CommitSha, PullNumber};
use grammar::Grammar;
use grammar::detail::Cited;
use grammar::lines::Lines;
use grammar::report::{AgentReport, BranchName, Ended, JobLink, Target};
use grammar::repository::SpecTrailer;
use invariants::Ignoring;
use newtype::{Display, Newtype};

use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Blocker, Detail};

#[derive(Debug, serde::Deserialize)]
pub struct Finishing {
    #[serde(rename = "stop_hook_active", default)]
    reminder: Reminder,
    #[serde(rename = "last_assistant_message", default)]
    said: Said,
    cwd: PathBuf,
    #[serde(rename = "agent_id", default)]
    agent: Option<AgentId>,
}

#[derive(serde::Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(from = "bool")]
pub enum Reminder {
    #[default]
    First,
    Repeated,
}

#[derive(serde::Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(from = "Option<String>")]
pub enum Said {
    Typed(Report),
    #[default]
    Untyped,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Report {
    Done(At),
    Blocked(At, Blocker),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum At {
    Pull(Pushed),
    Branch(Branched),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pushed {
    pull: PullNumber,
    head: CommitSha,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Branched {
    branch: Branch,
    head: CommitSha,
}

#[derive(serde::Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(try_from = "String")]
pub struct Branch(String);

#[derive(Debug, thiserror::Error)]
#[error("not a branch name of the form area/topic")]
pub struct Unbranched;

#[derive(serde::Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(from = "String")]
pub struct First {
    spec: Option<Detail>,
    title: String,
}

#[derive(Debug, serde::Deserialize)]
pub struct Compared {
    commits: Vec<Committed>,
}

#[derive(Debug, serde::Deserialize)]
struct Committed {
    commit: Message,
}

#[derive(Debug, serde::Deserialize)]
struct Message {
    message: First,
}

#[derive(Debug, serde::Deserialize)]
pub struct Opened {
    number: NonZeroU32,
}

#[derive(Newtype, Display, Clone, Copy, Debug, PartialEq, Eq)]
pub struct JobId(NonZeroU64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailedJob {
    check: CheckName,
    job: JobId,
}

impl Finishing {
    pub fn said(&self) -> &Said {
        &self.said
    }

    pub fn reminder(&self) -> Reminder {
        self.reminder
    }

    pub fn directory(&self) -> &Path {
        &self.cwd
    }

    pub fn agent(&self) -> Option<&AgentId> {
        self.agent.as_ref()
    }
}

impl From<bool> for Reminder {
    fn from(active: bool) -> Reminder {
        if active { Reminder::Repeated } else { Reminder::First }
    }
}

impl From<Option<String>> for Said {
    fn from(said: Option<String>) -> Said {
        said.as_deref().and_then(AgentReport::read).and_then(Report::typed).map_or_default(Said::Typed)
    }
}

impl Report {
    fn typed(read: AgentReport<'_>) -> Option<Report> {
        let head = read.head().parse::<CommitSha>().ignoring(Ignored::Untyped)?;
        let at = match read.target() {
            Target::Pull(pull) => At::Pull(Pushed::new(PullNumber::new(pull), head)),
            Target::Branch(branch) => At::Branch(Branched { branch: Branch::from(branch), head }),
        };
        match read.ended() {
            Ended::Done => Some(Report::Done(at)),
            Ended::Blocked(cause) => Some(Report::Blocked(at, Blocker::from(cause))),
        }
    }

    pub fn at(&self) -> &At {
        match self {
            Report::Done(at) | Report::Blocked(at, _) => at,
        }
    }
}

impl At {
    pub fn head(&self) -> CommitSha {
        match self {
            At::Pull(pushed) => pushed.head(),
            At::Branch(branched) => branched.head(),
        }
    }
}

impl Pushed {
    pub fn new(pull: PullNumber, head: CommitSha) -> Pushed {
        Pushed { pull, head }
    }

    pub fn pull(self) -> PullNumber {
        self.pull
    }

    pub fn head(self) -> CommitSha {
        self.head
    }
}

impl Branched {
    pub fn branch(&self) -> &Branch {
        &self.branch
    }

    pub fn head(&self) -> CommitSha {
        self.head
    }
}

impl First {
    pub fn spec(&self) -> Option<&Detail> {
        self.spec.as_ref()
    }
}

impl From<String> for First {
    fn from(message: String) -> First {
        First {
            spec: SpecTrailer::read(&message).and_then(|trailer| Cited::read(trailer.value())).map(Detail::from),
            title: Lines::from(message.as_str()).into_iter().next().unwrap_or_default(),
        }
    }
}

impl Compared {
    pub fn first(self) -> Option<First> {
        self.commits.into_iter().next().map(|committed| committed.commit.message)
    }

    pub fn titles(self) -> Vec<String> {
        self.commits.into_iter().map(|committed| committed.commit.message.title).collect()
    }
}

impl Opened {
    pub fn pull(&self) -> PullNumber {
        PullNumber::new(self.number)
    }
}

impl From<BranchName<'_>> for Branch {
    fn from(lexed: BranchName<'_>) -> Branch {
        Branch(lexed.to_string())
    }
}

impl TryFrom<String> for Branch {
    type Error = Unbranched;

    fn try_from(text: String) -> Result<Branch, Unbranched> {
        BranchName::read(&text).map(Branch::from).ok_or(Unbranched)
    }
}

impl fmt::Display for Branch {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl FailedJob {
    pub fn new(check: CheckName, job: JobId) -> FailedJob {
        FailedJob { check, job }
    }

    pub fn check(&self) -> &CheckName {
        &self.check
    }

    pub fn job(&self) -> JobId {
        self.job
    }
}

impl JobId {
    pub fn linked(link: &str) -> Option<JobId> {
        JobLink::read(link).map(|linked| JobId::new(linked.job()))
    }
}
