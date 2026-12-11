use crate::cli::request::Given;
use json_ports::Switch;

use gh_ports::{CheckName, CommitSha, JobId, PullNumber};
use git_ports::Branch;
use grammar::Grammar;
use grammar::report::{AgentReport, Ended, Target};
use invariants::Ignoring;
use transcript_ports::Body;

use crate::cli::request::Blocker;
use crate::cli::request::ignored::Ignored;

#[derive(Debug, serde::Deserialize)]
pub struct Finishing {
    #[serde(rename = "stop_hook_active", default)]
    reminder: Reminder,
    #[serde(rename = "last_assistant_message", default)]
    said: Said,
    cwd: Given,
}

#[derive(serde::Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq)]
#[serde(from = "Switch")]
pub enum Reminder {
    #[default]
    First,
    Repeated,
}

#[derive(serde::Deserialize, Clone, Debug, Default, PartialEq, Eq)]
#[serde(from = "Option<Body>")]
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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailedJob {
    check: CheckName,
    job: JobId,
}

impl Finishing {
    pub fn made<'held, Held>(&'held self, built: impl FnOnce(&'held Said, Reminder, &'held Given) -> Held) -> Held {
        built(&self.said, self.reminder, &self.cwd)
    }
}

impl From<Switch> for Reminder {
    fn from(active: Switch) -> Reminder {
        match active {
            Switch::On => Reminder::Repeated,
            Switch::Off => Reminder::First,
        }
    }
}

impl From<Option<Body>> for Said {
    fn from(said: Option<Body>) -> Said {
        let read = said.as_ref().and_then(|body| AgentReport::read(body.read()));
        read.and_then(Report::typed).map_or_default(Said::Typed)
    }
}

impl Report {
    fn typed(read: AgentReport<'_>) -> Option<Report> {
        read.made(|ended, target, sha| {
            let head = sha.parse::<CommitSha>().ignoring(Ignored::Untyped)?;
            let at = match target {
                Target::Pull(pull) => At::Pull(Pushed::new(PullNumber::new(pull), head)),
                Target::Branch(branch) => At::Branch(Branched { branch: Branch::from(branch), head }),
            };
            match ended {
                Ended::Done => Some(Report::Done(at)),
                Ended::Blocked(cause) => Some(Report::Blocked(at, Blocker::from(cause))),
            }
        })
    }

    pub fn made<'held, Held>(&'held self, built: impl FnOnce(&'held At) -> Held) -> Held {
        match self {
            Report::Done(at) | Report::Blocked(at, _) => built(at),
        }
    }
}

impl At {
    pub fn head(&self) -> CommitSha {
        match self {
            At::Pull(pushed) => pushed.made(|_pull, head| head),
            At::Branch(branched) => branched.made(|_branch, head| head),
        }
    }
}

impl Pushed {
    pub fn new(pull: PullNumber, head: CommitSha) -> Pushed {
        Pushed { pull, head }
    }

    pub fn made<Held>(&self, built: impl FnOnce(PullNumber, CommitSha) -> Held) -> Held {
        built(self.pull, self.head)
    }
}

impl Branched {
    pub fn made<'held, Held>(&'held self, built: impl FnOnce(&'held Branch, CommitSha) -> Held) -> Held {
        built(&self.branch, self.head)
    }
}

impl FailedJob {
    pub fn new(check: CheckName, job: JobId) -> FailedJob {
        FailedJob { check, job }
    }

    pub fn made<'held, Held>(&'held self, built: impl FnOnce(&'held CheckName, JobId) -> Held) -> Held {
        built(&self.check, self.job)
    }
}
