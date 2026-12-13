use std::convert::Infallible;
use std::fmt;
use std::num::{NonZeroU32, NonZeroU64};

use git_ports::{Branch, CommitSha};
use grammar::Grammar;
use grammar::git::Hunks;
use grammar::lines::Lines;
use grammar::report::JobLink;
use json_derive::Foreign;
use newtype_derive::{Display, Newtype};
use timer_ports::Wall;

use crate::names::{CheckName, PullNumber, RunId};

#[derive(Debug, serde::Deserialize)]
pub struct Head {
    #[serde(rename = "headRefName")]
    branch: Branch,
    #[serde(rename = "headRefOid")]
    head: CommitSha,
}

#[derive(Foreign, Clone, Debug, PartialEq, Eq)]
pub struct Diff(String);

#[derive(Debug, serde::Deserialize)]
pub struct Viewed {
    #[serde(rename = "headRefOid")]
    head: CommitSha,
    body: PullBody,
    files: Vec<Changed>,
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
pub struct Changed {
    path: String,
    additions: u32,
    deletions: u32,
}

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
pub enum Mergeability {
    #[serde(rename = "MERGEABLE")]
    Clean,
    Conflicting,
    Unknown,
}

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
pub enum PullState {
    Merged,
    Open,
    Closed,
}

#[derive(Debug, serde::Deserialize)]
pub struct Opened {
    number: NonZeroU32,
}

#[derive(Debug, serde::Deserialize)]
pub struct Listed {
    number: PullNumber,
    state: PullState,
    title: String,
    #[serde(rename = "headRefName")]
    branch: HeadName,
    body: String,
}

#[derive(Debug, serde::Deserialize)]
pub struct Closed {
    number: PullNumber,
    #[serde(rename = "headRefName")]
    branch: HeadName,
    #[serde(rename = "headRefOid")]
    head: CommitSha,
    #[serde(rename = "mergedAt")]
    merged: Option<Wall>,
}

#[derive(Clone, Debug, serde::Deserialize)]
pub struct Open {
    number: PullNumber,
    #[serde(rename = "headRefOid")]
    head: CommitSha,
    #[serde(rename = "headRefName")]
    branch: Branch,
    mergeable: Mergeability,
    #[serde(default)]
    body: String,
}

#[derive(Debug, serde::Deserialize)]
pub struct Workflowed {
    #[serde(rename = "databaseId")]
    id: RunId,
    #[serde(rename = "headBranch")]
    branch: HeadName,
    #[serde(rename = "headSha")]
    head: CommitSha,
    #[serde(rename = "workflowName")]
    workflow: Workflow,
    attempt: NonZeroU32,
    status: Progress,
    conclusion: Conclusion,
    #[serde(rename = "updatedAt")]
    updated: Wall,
}

#[derive(
    serde::Deserialize,
    serde::Serialize,
    json_derive::Ours,
    strum::VariantArray,
    strum::Display,
    Clone,
    Copy,
    Debug,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
)]
#[serde(rename_all = "lowercase")]
#[strum(serialize_all = "lowercase")]
pub enum Workflow {
    Ci,
    Mutants,
    #[serde(other)]
    Other,
}

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Progress {
    Completed,
    #[serde(other)]
    Unfinished,
}

#[derive(serde::Serialize, json_derive::Ours, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RunStatus {
    Active,
    Passed,
    Failed,
    Cancelled,
}

#[derive(Debug, serde::Deserialize)]
pub struct Described {
    number: PullNumber,
    #[serde(rename = "headRefOid")]
    head: CommitSha,
    body: PullBody,
}

#[derive(Newtype, Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(transparent)]
pub struct PullBody(String);

#[derive(Debug, serde::Deserialize)]
#[serde(transparent)]
pub struct HeadName(String);

impl PullBody {
    const GENERATED: &'static str = "🤖 Generated with [Claude Code](https://claude.com/claude-code)";

    #[must_use]
    pub fn generated(spec: &impl fmt::Display) -> PullBody {
        PullBody(format!("{spec}\n\n{}", PullBody::GENERATED))
    }
}

impl AsRef<str> for HeadName {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, serde::Deserialize)]
pub struct Found {
    data: Data,
}

#[derive(Debug, serde::Deserialize)]
struct Data {
    repository: Holder,
}

#[derive(Debug, serde::Deserialize)]
struct Holder {
    #[serde(rename = "ref")]
    reference: Option<Targeted>,
}

#[derive(Debug, serde::Deserialize)]
struct Targeted {
    target: Oid,
}

#[derive(Debug, serde::Deserialize)]
struct Oid {
    oid: CommitSha,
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
    message: CommitMessage,
}

#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
pub struct CommitMessage(String);

impl AsRef<str> for CommitMessage {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

#[derive(Debug, serde::Deserialize)]
pub struct Check {
    name: CheckName,
    bucket: Bucket,
    link: Link,
}

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum Bucket {
    Pass,
    Skipping,
    Fail,
    Cancel,
    Pending,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Passed,
    Failed,
    Waiting,
}

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(from = "String")]
struct Link(Option<JobId>);

#[derive(Newtype, Display, Clone, Copy, Debug, PartialEq, Eq)]
pub struct JobId(NonZeroU64);

#[derive(Debug, serde::Deserialize)]
pub struct Run {
    #[serde(rename = "databaseId")]
    id: NonZeroU64,
    attempt: NonZeroU32,
}

#[derive(Debug, serde::Deserialize)]
pub struct Attempted {
    jobs: Vec<Job>,
}

#[derive(Debug, serde::Deserialize)]
struct Job {
    name: CheckName,
    conclusion: Conclusion,
}

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Conclusion {
    Success,
    Failure,
    TimedOut,
    Cancelled,
    Skipped,
    Neutral,
    StartupFailure,
    #[serde(other)]
    Unfinished,
}

impl Grammar<'_> for Diff {
    type Unread = Infallible;

    fn parsed(printed: &str) -> Result<Diff, Infallible> {
        Ok(Diff(printed.to_owned()))
    }
}

impl Diff {
    #[must_use]
    pub fn hunks(&self) -> Hunks<'_> {
        Hunks::from(self.0.as_str())
    }
}

impl Viewed {
    #[must_use]
    pub fn head(&self) -> CommitSha {
        self.head
    }

    #[must_use]
    pub fn body(&self) -> &PullBody {
        &self.body
    }

    #[must_use]
    pub fn net(&self, under: impl Fn(&str) -> bool) -> i64 {
        let changed = self.files.iter().filter(|file| under(&file.path));
        changed.map(|file| i64::from(file.additions) - i64::from(file.deletions)).sum()
    }
}

impl Head {
    #[must_use]
    pub fn branch(&self) -> &Branch {
        &self.branch
    }

    #[must_use]
    pub fn head(self) -> CommitSha {
        self.head
    }
}

impl Opened {
    #[must_use]
    pub fn pull(self) -> PullNumber {
        PullNumber::new(self.number)
    }
}

impl Listed {
    #[must_use]
    pub fn number(&self) -> PullNumber {
        self.number
    }

    #[must_use]
    pub fn state(&self) -> PullState {
        self.state
    }

    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    #[must_use]
    pub fn headed(&self) -> &HeadName {
        &self.branch
    }

    #[must_use]
    pub fn summary(&self) -> Option<String> {
        Lines::from(self.body.as_str()).into_iter().next()
    }
}

impl Open {
    #[must_use]
    pub fn number(&self) -> PullNumber {
        self.number
    }

    #[must_use]
    pub fn head(&self) -> CommitSha {
        self.head
    }

    #[must_use]
    pub fn branch(&self) -> &Branch {
        &self.branch
    }

    #[must_use]
    pub fn mergeable(&self) -> Mergeability {
        self.mergeable
    }

    #[must_use]
    pub fn summary(&self) -> Option<String> {
        Lines::from(self.body.as_str()).into_iter().next()
    }
}

impl Closed {
    #[must_use]
    pub fn number(&self) -> PullNumber {
        self.number
    }

    #[must_use]
    pub fn branch(&self) -> &HeadName {
        &self.branch
    }

    #[must_use]
    pub fn head(&self) -> CommitSha {
        self.head
    }

    #[must_use]
    pub fn merged(&self) -> Option<Wall> {
        self.merged
    }
}

impl Workflowed {
    #[must_use]
    pub fn id(&self) -> RunId {
        self.id
    }

    #[must_use]
    pub fn branch(&self) -> &HeadName {
        &self.branch
    }

    #[must_use]
    pub fn head(&self) -> CommitSha {
        self.head
    }

    #[must_use]
    pub fn workflow(&self) -> Workflow {
        self.workflow
    }

    #[must_use]
    pub fn attempt(&self) -> NonZeroU32 {
        self.attempt
    }

    #[must_use]
    pub fn updated(&self) -> Wall {
        self.updated
    }

    #[must_use]
    pub fn status(&self) -> RunStatus {
        match (self.status, self.conclusion) {
            (Progress::Unfinished, _) => RunStatus::Active,
            (Progress::Completed, Conclusion::Success) => RunStatus::Passed,
            (Progress::Completed, Conclusion::Cancelled) => RunStatus::Cancelled,
            (
                Progress::Completed,
                Conclusion::Failure
                | Conclusion::TimedOut
                | Conclusion::StartupFailure
                | Conclusion::Skipped
                | Conclusion::Neutral
                | Conclusion::Unfinished,
            ) => RunStatus::Failed,
        }
    }
}

impl Described {
    #[must_use]
    pub fn number(&self) -> PullNumber {
        self.number
    }

    #[must_use]
    pub fn head(&self) -> CommitSha {
        self.head
    }

    #[must_use]
    pub fn body(&self) -> &PullBody {
        &self.body
    }
}

impl Found {
    #[must_use]
    pub fn head(self) -> Option<CommitSha> {
        self.data.repository.reference.map(|targeted| targeted.target.oid)
    }
}

impl Compared {
    #[must_use]
    pub fn behind(self) -> Option<Compared> {
        (!self.commits.is_empty()).then_some(self)
    }

    #[must_use]
    pub fn messages(self) -> Vec<CommitMessage> {
        self.commits.into_iter().map(|committed| committed.commit.message).collect()
    }
}

impl Check {
    #[must_use]
    pub fn name(&self) -> &CheckName {
        &self.name
    }

    #[must_use]
    pub fn state(&self) -> State {
        match self.bucket {
            Bucket::Pass | Bucket::Skipping => State::Passed,
            Bucket::Fail | Bucket::Cancel => State::Failed,
            Bucket::Pending => State::Waiting,
        }
    }

    #[must_use]
    pub fn job(&self) -> Option<JobId> {
        self.link.0
    }
}

impl From<String> for Link {
    fn from(link: String) -> Link {
        Link(JobLink::read(&link).map(|linked| JobId::new(linked.job())))
    }
}

impl Run {
    pub(crate) fn id(&self) -> NonZeroU64 {
        self.id
    }

    pub(crate) fn attempt(&self) -> NonZeroU32 {
        self.attempt
    }
}

impl Attempted {
    #[must_use]
    pub fn gated(self) -> Option<CheckName> {
        self.jobs.into_iter().find_map(|job| match job.conclusion {
            Conclusion::Failure | Conclusion::TimedOut => Some(job.name),
            Conclusion::Success
            | Conclusion::Cancelled
            | Conclusion::Skipped
            | Conclusion::Neutral
            | Conclusion::StartupFailure
            | Conclusion::Unfinished => None,
        })
    }
}
