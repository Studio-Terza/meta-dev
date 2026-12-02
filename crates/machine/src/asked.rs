use std::path::PathBuf;
use std::time::Duration;

use dispatch_ports::{Call, Complained, Printed, Ran};
use timer_ports::{Deadline, Elapsed, Pause, Timeout, Wall};

pub trait Request {
    type Answer;

    fn asked(&self, now: Wall) -> Asked;

    fn heard(answered: &Answered, now: Wall) -> Self::Answer;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    Ran(Vec<Call>),
    Paused(Pause),
    Said(String),
    Read(PathBuf),
    Wrote(PathBuf, String),
    Appended(PathBuf, String),
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(from = "Recorded")]
pub struct Answered {
    took: Elapsed,
    ran: Vec<Result<Ran, Refusal>>,
    filed: Option<Result<String, Refusal>>,
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("{0}")]
    Said(String),
    #[error("nothing was recorded")]
    Unrecorded,
}

#[derive(Debug, serde::Deserialize)]
enum Recorded {
    Succeeded(String),
    Failed(String),
    Refused(String),
    Overdue,
    Unrun,
    Unstarted(String),
    Paused(u64),
    Said,
    Read(String),
    Unreadable(String),
    Written,
    Unwritable(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Say(pub String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fanned<R>(pub Vec<R>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read(pub PathBuf);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Write(pub PathBuf, pub String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Append(pub PathBuf, pub String);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spawn {
    pub program: String,
    pub arguments: Vec<String>,
    pub directory: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Written;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spawned {
    pub ran: Result<Ran, Refusal>,
    pub took: Elapsed,
    pub ended: Wall,
}

impl Answered {
    #[must_use]
    pub fn new(took: Elapsed, ran: Vec<Result<Ran, Refusal>>, filed: Option<Result<String, Refusal>>) -> Answered {
        Answered { took, ran, filed }
    }

    #[must_use]
    pub fn ran(&self) -> Option<&Ran> {
        self.ran.first().into_iter().flatten().next()
    }

    #[must_use]
    pub fn took(&self) -> Elapsed {
        self.took
    }

    fn filed(&self) -> Result<String, Refusal> {
        self.filed.clone().unwrap_or(Err(Refusal::Unrecorded))
    }
}

impl Asked {
    #[must_use]
    pub fn calls(self) -> Vec<Call> {
        match self {
            Asked::Ran(calls) => calls,
            Asked::Paused(_) | Asked::Said(_) | Asked::Read(_) | Asked::Wrote(..) | Asked::Appended(..) => Vec::new(),
        }
    }
}

impl Request for Pause {
    type Answer = Wall;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Paused(*self)
    }

    fn heard(_: &Answered, now: Wall) -> Wall {
        now
    }
}

impl Request for Say {
    type Answer = Wall;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Said(self.0.clone())
    }

    fn heard(_: &Answered, now: Wall) -> Wall {
        now
    }
}

impl<R: Request> Request for Fanned<R> {
    type Answer = Vec<R::Answer>;

    fn asked(&self, now: Wall) -> Asked {
        Asked::Ran(self.0.iter().flat_map(|request| request.asked(now).calls()).collect())
    }

    fn heard(answered: &Answered, now: Wall) -> Vec<R::Answer> {
        let each = answered.ran.iter().map(|ran| Answered { took: answered.took, ran: vec![ran.clone()], filed: None });
        each.map(|single| R::heard(&single, now)).collect()
    }
}

impl Request for Read {
    type Answer = Result<String, Refusal>;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Read(self.0.clone())
    }

    fn heard(answered: &Answered, _: Wall) -> Result<String, Refusal> {
        answered.filed()
    }
}

impl Request for Write {
    type Answer = Result<Written, Refusal>;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Wrote(self.0.clone(), self.1.clone())
    }

    fn heard(answered: &Answered, _: Wall) -> Result<Written, Refusal> {
        answered.filed().map(|_filed| Written)
    }
}

impl Request for Append {
    type Answer = Result<Written, Refusal>;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Appended(self.0.clone(), self.1.clone())
    }

    fn heard(answered: &Answered, _: Wall) -> Result<Written, Refusal> {
        answered.filed().map(|_filed| Written)
    }
}

impl Request for Spawn {
    type Answer = Spawned;

    fn asked(&self, now: Wall) -> Asked {
        let deadline = Deadline::after(now, Timeout::new(u32::MAX));
        let call = Call::new(self.program.clone(), self.arguments.clone(), self.directory.clone(), deadline);
        Asked::Ran(vec![call.inherited()])
    }

    fn heard(answered: &Answered, now: Wall) -> Spawned {
        let ran = answered.ran.first().cloned().unwrap_or(Err(Refusal::Unrecorded));
        Spawned { ran, took: answered.took, ended: now }
    }
}

impl From<Recorded> for Answered {
    fn from(recorded: Recorded) -> Answered {
        let ran = |ran: Result<Ran, Refusal>| Answered { took: Elapsed::default(), ran: vec![ran], filed: None };
        let filed =
            |filed: Result<String, Refusal>| Answered { took: Elapsed::default(), ran: Vec::new(), filed: Some(filed) };
        match recorded {
            Recorded::Succeeded(printed) => ran(Ok(Ran::Succeeded(Printed::new(printed)))),
            Recorded::Failed(printed) => ran(Ok(Ran::Failed(Printed::new(printed), Complained::default()))),
            Recorded::Refused(complained) => ran(Ok(Ran::Failed(Printed::default(), Complained::new(complained)))),
            Recorded::Overdue => ran(Ok(Ran::Overdue)),
            Recorded::Unrun => ran(Err(Refusal::Unrecorded)),
            Recorded::Unstarted(said) => ran(Err(Refusal::Said(said))),
            Recorded::Paused(seconds) => {
                Answered { took: Elapsed::from(Duration::from_secs(seconds)), ran: Vec::new(), filed: None }
            }
            Recorded::Said => Answered { took: Elapsed::default(), ran: Vec::new(), filed: None },
            Recorded::Read(text) => filed(Ok(text)),
            Recorded::Unreadable(said) | Recorded::Unwritable(said) => filed(Err(Refusal::Said(said))),
            Recorded::Written => filed(Ok(String::new())),
        }
    }
}
