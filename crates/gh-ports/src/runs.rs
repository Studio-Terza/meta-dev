use std::num::{NonZeroU32, NonZeroU64};
use std::path::PathBuf;

use design_messages::{CheckName, CommitSha};
use dispatch_ports::{Call, Command, Ran};
use port_core::Request;
use timer_ports::Deadline;

use crate::checks::JobId;
use crate::gh::{Gh, Unread};

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[answer(Result<Vec<Run>, Unread>)]
pub struct RunList {
    commit: CommitSha,
}

#[derive(Debug, serde::Deserialize)]
pub struct Run {
    #[serde(rename = "databaseId")]
    id: NonZeroU64,
    attempt: NonZeroU32,
}

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[answer(Result<Attempted, Unread>)]
pub struct RunAttempt {
    run: NonZeroU64,
    number: u32,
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

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[answer(Option<Ran>)]
pub struct JobLog {
    job: JobId,
}

impl RunList {
    const FIELDS: &'static str = "databaseId,attempt";

    #[must_use]
    pub fn new(commit: CommitSha) -> RunList {
        RunList { commit }
    }
}

impl Command for RunList {
    fn call(&self, directory: PathBuf, deadline: Deadline) -> Call {
        let commit = self.commit.to_string();
        Gh::call(&["run", "list", "--commit", &commit, "--json", RunList::FIELDS], directory, deadline)
    }

    fn answer(ran: Option<&Ran>) -> Result<Vec<Run>, Unread> {
        Gh::decoded(ran.and_then(Ran::succeeded))
    }
}

impl Run {
    pub fn earlier(&self) -> impl Iterator<Item = RunAttempt> + use<'_> {
        (1..self.attempt.get()).map(|number| RunAttempt { run: self.id, number })
    }
}

impl Command for RunAttempt {
    fn call(&self, directory: PathBuf, deadline: Deadline) -> Call {
        let run = self.run.to_string();
        let number = self.number.to_string();
        Gh::call(&["run", "view", &run, "--attempt", &number, "--json", "jobs"], directory, deadline)
    }

    fn answer(ran: Option<&Ran>) -> Result<Attempted, Unread> {
        Gh::decoded(ran.and_then(Ran::succeeded))
    }
}

impl Attempted {
    #[must_use]
    pub fn gated(self) -> Option<CheckName> {
        self.jobs.into_iter().find_map(Job::gated)
    }
}

impl Job {
    fn gated(self) -> Option<CheckName> {
        match self.conclusion {
            Conclusion::Failure | Conclusion::TimedOut => Some(self.name),
            Conclusion::Success
            | Conclusion::Cancelled
            | Conclusion::Skipped
            | Conclusion::Neutral
            | Conclusion::StartupFailure
            | Conclusion::Unfinished => None,
        }
    }
}

impl JobLog {
    #[must_use]
    pub fn new(job: JobId) -> JobLog {
        JobLog { job }
    }
}

impl Command for JobLog {
    fn call(&self, directory: PathBuf, deadline: Deadline) -> Call {
        let job = self.job.to_string();
        Gh::call(&["run", "view", "--job", &job, "--log-failed"], directory, deadline)
    }

    fn answer(ran: Option<&Ran>) -> Option<Ran> {
        ran.cloned()
    }
}
