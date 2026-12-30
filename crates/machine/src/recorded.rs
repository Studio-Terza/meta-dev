use std::cell::RefCell;
use std::time::Duration;
use std::vec;

use console_ports::Shown;
use dispatch_ports::{Call, Complained, Printed, Ran};
use file_ports::{Bytes, Kind, Location, Size, Text};
use newtype::Newtype;
use newtype_derive::{Deserialize, Newtype};
use store_ports::Value;
use timer_ports::{Elapsed, Pause, Timeout, Wall};

use crate::asked::{Refusal, Tailed, Written};
use crate::state::{Answerer, Exhausted};
use crate::statement::Statement;

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(transparent)]
pub struct Answered(Recorded);

#[derive(Clone, Debug, serde::Deserialize)]
enum Recorded {
    Succeeded(Recording),
    SucceededAfter(Seconds),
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
    Missing,
    Taken,
    Tailed { text: Recording, touched: Minutes },
    Kind(Kinded),
    Listed(Vec<Recording>),
    Rows(Vec<Vec<Cell>>),
    Committed(Changed),
}

#[derive(Debug)]
pub struct Recordings(RefCell<vec::IntoIter<Answered>>);

#[derive(Newtype, Deserialize, Clone, Debug, PartialEq, Eq)]
struct Recording(String);

#[derive(Newtype, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Seconds(u64);

#[derive(Newtype, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Minutes(u64);

#[derive(Newtype, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Changed(usize);

#[derive(Newtype, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
struct Whole(i64);

#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
enum Kinded {
    File,
    Directory,
    Link,
    Missing,
}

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
        Recordings(RefCell::new(answers.into_iter()))
    }

    fn heard<Told: From<Recorded>>(&self) -> Result<Told, Exhausted> {
        self.0.borrow_mut().next().map(|Answered(recorded)| Told::from(recorded)).ok_or(Exhausted)
    }
}

impl Answerer for Recordings {
    fn ran(&self, calls: Vec<Call>, now: &mut Wall) -> Result<Vec<Result<Ran, Refusal>>, Exhausted> {
        let timed = calls.iter().map(|_call| self.heard()).collect::<Result<Vec<Timed>, Exhausted>>()?;
        *now = now.after(timed.iter().map(|one| one.took).max().unwrap_or_default());
        Ok(timed.into_iter().map(|one| one.ran).collect())
    }

    fn paused(&self, _pause: Pause, now: Wall) -> Result<Wall, Exhausted> {
        Ok(now.after(self.heard()?))
    }

    fn said(&self, _line: &Shown, now: Wall) -> Result<Wall, Exhausted> {
        Ok(now.after(self.heard()?))
    }

    fn read(&self, _file: &Location) -> Result<Result<Bytes, Refusal>, Exhausted> {
        self.heard()
    }

    fn read_from(&self, _file: &Location, _from: Size) -> Result<Result<Bytes, Refusal>, Exhausted> {
        self.heard()
    }

    fn tailed(&self, _file: &Location, _length: Size, _bound: Timeout) -> Result<Result<Tailed, Refusal>, Exhausted> {
        self.heard()
    }

    fn kind(&self, _file: &Location) -> Result<Kind, Exhausted> {
        self.heard()
    }

    fn listed(&self, _directory: &Location) -> Result<Result<Vec<Location>, Refusal>, Exhausted> {
        self.heard()
    }

    fn made(&self, _directory: &Location) -> Result<Result<Written, Refusal>, Exhausted> {
        self.heard()
    }

    fn wrote(&self, _file: &Location, _text: &Text) -> Result<Result<Written, Refusal>, Exhausted> {
        self.heard()
    }

    fn appended(&self, _file: &Location, _text: &Text) -> Result<Result<Written, Refusal>, Exhausted> {
        self.heard()
    }

    fn locked(&self, _file: &Location) -> Result<Result<Written, Refusal>, Exhausted> {
        self.heard()
    }

    fn unlocked(&self, _file: &Location) -> Result<Result<Written, Refusal>, Exhausted> {
        self.heard()
    }

    fn fetched(&self, _statement: &Statement) -> Result<Result<Vec<Vec<Value>>, Refusal>, Exhausted> {
        self.heard()
    }

    fn committed(&self, _statements: &[Statement]) -> Result<Result<store_ports::Written, Refusal>, Exhausted> {
        self.heard()
    }
}

impl From<Recorded> for Refusal {
    fn from(recorded: Recorded) -> Refusal {
        match recorded {
            Recorded::Unreadable(said) | Recorded::Unwritable(said) | Recorded::Unstarted(said) => {
                Refusal::said(said.0)
            }
            Recorded::Missing => Refusal::Missing,
            Recorded::Taken => Refusal::Taken,
            _ => Refusal::Unrecorded,
        }
    }
}

impl From<Recorded> for Elapsed {
    fn from(recorded: Recorded) -> Elapsed {
        match recorded {
            Recorded::Paused(seconds) | Recorded::SucceededAfter(seconds) => {
                Elapsed::from(Duration::from_secs(seconds.0))
            }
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

impl From<Recorded> for Kind {
    fn from(recorded: Recorded) -> Kind {
        match recorded {
            Recorded::Kind(Kinded::File) => Kind::File,
            Recorded::Kind(Kinded::Directory) => Kind::Directory,
            Recorded::Kind(Kinded::Link) => Kind::Link,
            _ => Kind::Missing,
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
            Recorded::Committed(rows) => Ok(store_ports::Written::new(rows.0)),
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
