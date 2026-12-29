use std::fmt;
use std::num::{NonZeroU32, NonZeroU64};

use cites::Cites;
use git_ports::CommitSha;
use newtype_derive::{Deserialize, Display, Newtype, Serialize, Spelled};

use crate::names::CheckName;

#[derive(serde::Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
pub enum Mergeability {
    #[serde(rename = "MERGEABLE")]
    Clean,
    Conflicting,
    Unknown,
}

#[derive(serde::Deserialize, Spelled, strum::Display, strum::EnumString, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "UPPERCASE")]
#[strum(serialize_all = "lowercase")]
pub enum PullState {
    Merged,
    Open,
    Closed,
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
pub enum Progress {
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

#[derive(Newtype, Display, Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(transparent)]
pub struct PullBody(String);

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct HeadName(String);

impl PullBody {
    const GENERATED: &'static str = "🤖 Generated with [Claude Code](https://claude.com/claude-code)";

    #[must_use]
    pub fn generated(spec: &impl fmt::Display) -> PullBody {
        PullBody(format!("{spec}\n\n{}", PullBody::GENERATED))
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
    message: Cites,
}

#[derive(Debug, serde::Deserialize)]
pub struct Check {
    name: CheckName,
    bucket: Bucket,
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
pub enum Conclusion {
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

impl RunStatus {
    #[must_use]
    pub fn concluded(status: Progress, conclusion: Conclusion) -> RunStatus {
        match (status, conclusion) {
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
    pub fn cites(self) -> Cites {
        self.commits.into_iter().map(|committed| committed.commit.message).collect()
    }
}

impl Check {
    #[must_use]
    pub fn passed(&self, name: &CheckName) -> Option<&Check> {
        let green = matches!(self.bucket, Bucket::Pass | Bucket::Skipping);
        (green && self.name == *name).then_some(self)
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
