use crate::cli::request::{Given, Title};
use json_ports::Switch;

use design_messages::{AgentId, CheckName, CommitSha, PullNumber};
use gh_ports::{CommitMessage, JobId};
use git_ports::Branch;
use grammar::Grammar;
use grammar::detail::{Cited, Delivery};
use grammar::lines::Lines;
use grammar::report::{AgentReport, Ended, Target};
use grammar::repository::SpecTrailer;
use invariants::Ignoring;
use transcript_ports::Body;

use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Blocker, Detail};

#[derive(Debug, serde::Deserialize)]
pub struct Finishing {
    #[serde(rename = "stop_hook_active", default)]
    reminder: Reminder,
    #[serde(rename = "last_assistant_message", default)]
    said: Said,
    cwd: Given,
    #[serde(rename = "agent_id", default)]
    agent: Option<AgentId>,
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
pub struct First {
    spec: Option<Detail>,
    delivery: Delivery,
    title: Title,
}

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

    pub fn directory(&self) -> &Given {
        &self.cwd
    }

    pub fn agent(&self) -> Option<&AgentId> {
        self.agent.as_ref()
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

    pub fn delivery(&self) -> Delivery {
        self.delivery
    }

    pub fn title(self) -> Title {
        self.title
    }
}

impl From<&CommitMessage> for First {
    fn from(said: &CommitMessage) -> First {
        let message: &str = said.as_ref();
        let cited = SpecTrailer::read(message).and_then(|trailer| Cited::read(trailer.value()));
        First {
            spec: cited.map(Detail::from),
            delivery: cited.map_or(Delivery::Complete, |read| read.delivery()),
            title: Title::new(Lines::from(message).into_iter().next().unwrap_or_default()),
        }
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
