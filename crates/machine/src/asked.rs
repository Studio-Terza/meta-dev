use std::path::PathBuf;
use std::time::Duration;

use console_ports::Shown;
use dispatch_ports::{Call, Complained, Printed, Ran};
use file_ports::Text;
use newtype::{Deserialize, Display, Newtype};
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
    Said(Shown),
    Read(File),
    Wrote(File, Text),
    Appended(File, Text),
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Deserialize)]
#[serde(from = "Recorded")]
pub struct Answered {
    took: Elapsed,
    ran: Vec<Result<Ran, Refusal>>,
    filed: Option<Result<Text, Refusal>>,
}

#[derive(Newtype, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct File(PathBuf);

#[derive(Newtype, Display, Clone, Debug, PartialEq, Eq)]
pub struct Reason(String);

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
pub struct Program(String);

#[derive(Newtype, Clone, Debug, PartialEq, Eq)]
pub struct Word(String);

#[derive(Newtype, Deserialize, Clone, Debug, PartialEq, Eq)]
struct Recording(String);

#[derive(Newtype, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Seconds(u64);

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Refusal {
    #[error("{0}")]
    Said(Reason),
    #[error("nothing was recorded")]
    Unrecorded,
}

#[derive(Debug, serde::Deserialize)]
enum Recorded {
    Succeeded(Recording),
    Failed(Recording),
    Refused(Recording),
    Overdue,
    Unrun,
    Unstarted(Recording),
    Paused(Seconds),
    Said,
    Read(Recording),
    Unreadable(Recording),
    Written,
    Unwritable(Recording),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Say(pub Shown);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fanned<R>(pub Vec<R>);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Read(pub File);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Write(pub File, pub Text);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Append(pub File, pub Text);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spawn {
    pub program: Program,
    pub arguments: Vec<Word>,
    pub directory: File,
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
    pub fn new(took: Elapsed, ran: Vec<Result<Ran, Refusal>>, filed: Option<Result<Text, Refusal>>) -> Answered {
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

    fn filed(&self) -> Result<Text, Refusal> {
        self.filed.clone().unwrap_or(Err(Refusal::Unrecorded))
    }
}

impl Refusal {
    #[must_use]
    pub fn said(reason: impl std::fmt::Display) -> Refusal {
        Refusal::Said(Reason(reason.to_string()))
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
    type Answer = Result<Text, Refusal>;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Read(self.0.clone())
    }

    fn heard(answered: &Answered, _: Wall) -> Result<Text, Refusal> {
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
        let arguments = self.arguments.iter().map(|word| word.0.clone()).collect();
        let call = Call::new(self.program.0.clone(), arguments, self.directory.0.clone(), deadline);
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
            |filed: Result<Text, Refusal>| Answered { took: Elapsed::default(), ran: Vec::new(), filed: Some(filed) };
        match recorded {
            Recorded::Succeeded(printed) => ran(Ok(Ran::Succeeded(Printed::new(printed.0)))),
            Recorded::Failed(printed) => ran(Ok(Ran::Failed(Printed::new(printed.0), Complained::default()))),
            Recorded::Refused(complained) => ran(Ok(Ran::Failed(Printed::default(), Complained::new(complained.0)))),
            Recorded::Overdue => ran(Ok(Ran::Overdue)),
            Recorded::Unrun => ran(Err(Refusal::Unrecorded)),
            Recorded::Unstarted(said) => ran(Err(Refusal::Said(Reason(said.0)))),
            Recorded::Paused(seconds) => {
                Answered { took: Elapsed::from(Duration::from_secs(seconds.0)), ran: Vec::new(), filed: None }
            }
            Recorded::Said => Answered { took: Elapsed::default(), ran: Vec::new(), filed: None },
            Recorded::Read(text) => filed(Ok(Text::new(text.0))),
            Recorded::Unreadable(said) | Recorded::Unwritable(said) => filed(Err(Refusal::Said(Reason(said.0)))),
            Recorded::Written => filed(Ok(Text::default())),
        }
    }
}
