use std::num::NonZeroU64;
use std::path::PathBuf;

use design_messages::{CheckName, PullNumber};
use dispatch_ports::{Call, Command, Ran};
use grammar::Grammar;
use grammar::report::JobLink;
use newtype::{Display, Newtype};
use port_core::Request;
use timer_ports::Deadline;

use crate::gh::{Gh, Unread};

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[answer(Result<Vec<Check>, Unread>)]
pub struct ChecksList {
    pull: PullNumber,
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

#[derive(Request, Clone, Copy, Debug, PartialEq, Eq)]
#[answer(Option<Ran>)]
pub struct ChecksWatch {
    pull: PullNumber,
}

#[derive(Request, Clone, Debug, PartialEq, Eq)]
#[answer(Option<Ran>)]
pub struct LabelEdit {
    pull: PullNumber,
    change: Change,
    label: String,
}

#[derive(strum::IntoStaticStr, Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    #[strum(serialize = "--add-label")]
    Added,
    #[strum(serialize = "--remove-label")]
    Removed,
}

impl ChecksList {
    const FIELDS: &'static str = "name,bucket,link";

    #[must_use]
    pub fn new(pull: PullNumber) -> ChecksList {
        ChecksList { pull }
    }
}

impl Command for ChecksList {
    fn call(&self, directory: PathBuf, deadline: Deadline) -> Call {
        let pull = self.pull.to_string();
        Gh::call(&["pr", "checks", &pull, "--json", ChecksList::FIELDS], directory, deadline)
    }

    fn answer(ran: Option<&Ran>) -> Result<Vec<Check>, Unread> {
        let printed = match ran {
            Some(Ran::Succeeded(printed) | Ran::Failed(printed, _)) => Some(printed),
            Some(Ran::Overdue) | None => None,
        };
        Gh::decoded(printed)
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
        Link(JobId::linked(&link))
    }
}

impl JobId {
    #[must_use]
    pub fn linked(link: &str) -> Option<JobId> {
        JobLink::read(link).map(|linked| JobId::new(linked.job()))
    }
}

impl ChecksWatch {
    #[must_use]
    pub fn new(pull: PullNumber) -> ChecksWatch {
        ChecksWatch { pull }
    }
}

impl Command for ChecksWatch {
    fn call(&self, directory: PathBuf, deadline: Deadline) -> Call {
        let pull = self.pull.to_string();
        Gh::call(&["pr", "checks", &pull, "--watch", "--fail-fast"], directory, deadline)
    }

    fn answer(ran: Option<&Ran>) -> Option<Ran> {
        ran.cloned()
    }
}

impl LabelEdit {
    #[must_use]
    pub fn new(pull: PullNumber, change: Change, label: String) -> LabelEdit {
        LabelEdit { pull, change, label }
    }
}

impl Command for LabelEdit {
    fn call(&self, directory: PathBuf, deadline: Deadline) -> Call {
        let pull = self.pull.to_string();
        Gh::call(&["pr", "edit", &pull, self.change.into(), &self.label], directory, deadline)
    }

    fn answer(ran: Option<&Ran>) -> Option<Ran> {
        ran.cloned()
    }
}
