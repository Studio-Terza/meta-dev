use std::cell::RefCell;
use std::time::Duration;
use std::{fmt, vec};

use console_ports::Shown;
use dispatch_ports::{Call, Complained, Printed, Ran};
use file_ports::{Bytes, Location, Size, Text};
use newtype::{Count, Newtype};
use newtype_derive::Deserialize;
use store_ports::Value;
use timer_ports::{Elapsed, Pause, Seconds, Timeout, Wall};

use crate::asked::{Refusal, Tailed, Written};
use crate::state::{Answerer, Exhausted};
use crate::statement::Statement;

#[derive(json_derive::Foreign, Clone, Debug, serde::Deserialize)]
#[serde(transparent)]
pub struct Answered(Recorded);

#[derive(Clone, Debug, serde::Deserialize)]
enum Recorded {
    Succeeded(Recording),
    SucceededAfter(Timeout),
    Failed(Recording),
    Refused(Recording),
    Overdue,
    Unrun,
    Unstarted(Recording),
    Paused(Timeout),
    Said,
    Read(Recording),
    Unreadable(Recording),
    Written,
    Unwritable(Recording),
    Missing,
    Tailed { text: Recording, touched: Minutes },
    Listed(Vec<Recording>),
    Rows(Vec<Vec<Cell>>),
    Committed(Count),
}

#[derive(Debug)]
pub struct Recordings {
    answers: RefCell<vec::IntoIter<Answered>>,
    asked: RefCell<Recording>,
}

#[derive(Deserialize, Clone, Debug, Default, PartialEq, Eq)]
struct Recording(String);

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Minutes(u64);

#[derive(Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Whole(i64);

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(untagged)]
enum Cell {
    Integer(Whole),
    Text(Recording),
}

#[derive(Debug)]
struct Timed {
    took: Elapsed,
    ran: Result<Ran, Refusal>,
}

impl Recordings {
    #[must_use]
    pub fn new(answers: Vec<Answered>) -> Recordings {
        Recordings { answers: RefCell::new(answers.into_iter()), asked: RefCell::default() }
    }

    #[must_use]
    pub fn told(self) -> Shown {
        Shown::said(self.asked.into_inner().0)
    }

    fn noted(&self, asked: fmt::Arguments<'_>) {
        self.asked.replace_with(|told| Recording(format!("{}{asked}\n", told.0)));
    }

    fn next<Told: From<Recorded>>(&self) -> Result<Told, Exhausted> {
        self.answers.borrow_mut().next().map(|Answered(recorded)| Told::from(recorded)).ok_or(Exhausted)
    }

    fn heard<Told: From<Recorded>>(&self, asked: fmt::Arguments<'_>) -> Result<Told, Exhausted> {
        self.noted(asked);
        self.next()
    }
}

impl Answerer for Recordings {
    fn ran(&self, calls: Vec<Call>, now: &mut Wall) -> Result<Vec<Result<Ran, Refusal>>, Exhausted> {
        let within = |call: &Call| Seconds::from(call.deadline(*now).left(*now));
        let told: Vec<String> = calls.iter().map(|call| format!("\n+{} {call}", within(call))).collect();
        self.noted(format_args!("run {} at once{}", calls.len(), told.concat()));
        let timed = calls.iter().map(|_call| self.next()).collect::<Result<Vec<Timed>, Exhausted>>()?;
        *now = now.after(timed.iter().map(|one| one.took).max().unwrap_or_default());
        Ok(timed.into_iter().map(|one| one.ran).collect())
    }

    fn paused(&self, pause: Pause, now: Wall) -> Result<Wall, Exhausted> {
        let rest = Seconds::from(Elapsed::from(Duration::from(pause)));
        Ok(now.after(self.heard(format_args!("pause {rest}"))?))
    }

    fn said(&self, line: &Shown, now: Wall) -> Result<Wall, Exhausted> {
        Ok(now.after(self.heard(format_args!("say {line}"))?))
    }

    fn read(&self, file: &Location) -> Result<Result<Bytes, Refusal>, Exhausted> {
        self.heard(format_args!("read {}", file.display()))
    }

    fn read_from(&self, file: &Location, from: Size) -> Result<Result<Bytes, Refusal>, Exhausted> {
        self.heard(format_args!("read {} from {from}", file.display()))
    }

    fn tailed(&self, file: &Location, length: Size, bound: Timeout) -> Result<Result<Tailed, Refusal>, Exhausted> {
        self.heard(format_args!("tail {} last {length} within {}", file.display(), Seconds::from(bound)))
    }

    fn listed(&self, directory: &Location) -> Result<Result<Vec<Location>, Refusal>, Exhausted> {
        self.heard(format_args!("list {}", directory.display()))
    }

    fn made(&self, directory: &Location) -> Result<Result<Written, Refusal>, Exhausted> {
        self.heard(format_args!("make {}", directory.display()))
    }

    fn wrote(&self, file: &Location, text: &Text) -> Result<Result<Written, Refusal>, Exhausted> {
        self.heard(format_args!("write {}:\n{text}", file.display()))
    }

    fn appended(&self, file: &Location, text: &Text) -> Result<Result<Written, Refusal>, Exhausted> {
        self.heard(format_args!("append {}:\n{text}", file.display()))
    }

    fn fetched(&self, statement: &Statement) -> Result<Result<Vec<Vec<Value>>, Refusal>, Exhausted> {
        self.heard(format_args!("fetch {statement:?}"))
    }

    fn committed(&self, statements: &[Statement]) -> Result<Result<store_ports::Written, Refusal>, Exhausted> {
        let told: Vec<String> = statements.iter().map(|statement| format!("commit {statement:?}")).collect();
        self.heard(format_args!("{}", told.join("\n")))
    }
}

impl From<Recorded> for Refusal {
    fn from(recorded: Recorded) -> Refusal {
        match recorded {
            Recorded::Unreadable(said) | Recorded::Unwritable(said) | Recorded::Unstarted(said) => {
                Refusal::said(said.0)
            }
            Recorded::Missing => Refusal::Missing,
            _ => Refusal::Unrecorded,
        }
    }
}

impl From<Recorded> for Elapsed {
    fn from(recorded: Recorded) -> Elapsed {
        match recorded {
            Recorded::Paused(took) | Recorded::SucceededAfter(took) => Elapsed::from(took),
            _ => Elapsed::default(),
        }
    }
}

impl From<Recorded> for Timed {
    fn from(recorded: Recorded) -> Timed {
        let ran = match recorded.clone() {
            Recorded::Succeeded(printed) => Ok(Ran::Succeeded(Printed::new(printed.0))),
            Recorded::SucceededAfter(_) => Ok(Ran::Succeeded(Printed::default())),
            Recorded::Failed(printed) => Ok(Ran::Failed(Printed::new(printed.0), Complained::default())),
            Recorded::Refused(complained) => Ok(Ran::Failed(Printed::default(), Complained::new(complained.0))),
            Recorded::Overdue => Ok(Ran::Overdue),
            other => Err(Refusal::from(other)),
        };
        Timed { took: Elapsed::from(recorded), ran }
    }
}

impl From<Recorded> for Result<Bytes, Refusal> {
    fn from(recorded: Recorded) -> Result<Bytes, Refusal> {
        match recorded {
            Recorded::Read(text) => Ok(Bytes::new(text.0.into_bytes())),
            other => Err(Refusal::from(other)),
        }
    }
}

impl From<Recorded> for Result<Tailed, Refusal> {
    fn from(recorded: Recorded) -> Result<Tailed, Refusal> {
        match recorded {
            Recorded::Tailed { text, touched } => {
                let quiet = Elapsed::from(Duration::from_secs(touched.0.saturating_mul(60)));
                Ok(Tailed::new(Bytes::new(text.0.into_bytes()), quiet))
            }
            other => Err(Refusal::from(other)),
        }
    }
}

impl From<Recorded> for Result<Vec<Location>, Refusal> {
    fn from(recorded: Recorded) -> Result<Vec<Location>, Refusal> {
        match recorded {
            Recorded::Listed(paths) => Ok(paths.into_iter().map(|path| Location::from(path.0)).collect()),
            other => Err(Refusal::from(other)),
        }
    }
}

impl From<Recorded> for Result<Written, Refusal> {
    fn from(recorded: Recorded) -> Result<Written, Refusal> {
        match recorded {
            Recorded::Written => Ok(Written),
            other => Err(Refusal::from(other)),
        }
    }
}

impl From<Recorded> for Result<Vec<Vec<Value>>, Refusal> {
    fn from(recorded: Recorded) -> Result<Vec<Vec<Value>>, Refusal> {
        match recorded {
            Recorded::Rows(rows) => {
                Ok(rows.into_iter().map(|row| row.into_iter().map(Value::from).collect()).collect())
            }
            other => Err(Refusal::from(other)),
        }
    }
}

impl From<Recorded> for Result<store_ports::Written, Refusal> {
    fn from(recorded: Recorded) -> Result<store_ports::Written, Refusal> {
        match recorded {
            Recorded::Committed(rows) => Ok(store_ports::Written::new(rows)),
            other => Err(Refusal::from(other)),
        }
    }
}

impl From<Cell> for Value {
    fn from(cell: Cell) -> Value {
        match cell {
            Cell::Integer(integer) => Value::Integer(integer.0),
            Cell::Text(text) => Value::Text(text.0),
        }
    }
}
