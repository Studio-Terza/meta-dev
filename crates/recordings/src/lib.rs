use std::cell::RefCell;
use std::{fmt, vec};

use console_ports::Shown;
use dispatch_ports::{Call, Complained, Printed, Ran};
use file_ports::{Bytes, Location, Size, Text};
use machine::{Answerer, FileOf, Refusal, Statement, Written};
use newtype::{Count, Newtype};
use newtype_derive::Deserialize;
use store_ports::Value;
use timer_ports::{Elapsed, Seconds, Timeout, Wall};

#[derive(json_derive::Foreign, Clone, Debug, serde::Deserialize)]
#[serde(transparent)]
pub struct Answered(Recorded);

#[derive(Clone, Debug, serde::Deserialize)]
enum Recorded {
    Succeeded(Recording),
    Failed(Recording),
    Overdue,
    Read(Recording),
    Refused(Recording),
    Written,
    Missing,
    Idled(Timeout),
    Listed(Vec<Location>),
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
struct Whole(i64);

#[derive(Clone, Debug, serde::Deserialize)]
#[serde(untagged)]
enum Cell {
    Integer(Whole),
    Text(Recording),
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

    fn next(&self) -> Result<Recorded, Refusal> {
        self.answers.borrow_mut().next().map(|Answered(recorded)| recorded).ok_or(Refusal::Unrecorded)
    }

    fn heard(&self, asked: fmt::Arguments<'_>) -> Result<Recorded, Refusal> {
        self.noted(asked);
        self.next()
    }

    fn ending(&self) -> Result<Ran, Refusal> {
        match self.next()? {
            Recorded::Succeeded(printed) => Ok(Ran::Succeeded(Printed::new(printed.0))),
            Recorded::Failed(printed) => Ok(Ran::Failed(Printed::new(printed.0), Complained::default())),
            Recorded::Overdue => Ok(Ran::Overdue),
            other => Err(Refusal::from(other)),
        }
    }

    fn reading(&self, asked: fmt::Arguments<'_>) -> Result<Bytes, Refusal> {
        match self.heard(asked)? {
            Recorded::Read(text) => Ok(Bytes::new(text.0.into_bytes())),
            other => Err(Refusal::from(other)),
        }
    }

    fn writing(&self, asked: fmt::Arguments<'_>) -> Result<Written, Refusal> {
        match self.heard(asked)? {
            Recorded::Written => Ok(Written),
            other => Err(Refusal::from(other)),
        }
    }
}

impl Answerer for Recordings {
    fn ran(&self, calls: &[Call]) -> Vec<Result<Ran, Refusal>> {
        let now = Wall::now();
        let within = |call: &Call| Seconds::from(call.deadline(now).left(now));
        let told: Vec<String> = calls.iter().map(|call| format!("\n+{} {call}", within(call))).collect();
        self.noted(format_args!("run {} at once{}", calls.len(), told.concat()));
        calls.iter().map(|_call| self.ending()).collect()
    }

    fn read(&self, file: &Location) -> Result<Bytes, Refusal> {
        self.reading(format_args!("read {}", file.display()))
    }

    fn read_from(&self, file: &Location, from: Size) -> Result<Bytes, Refusal> {
        self.reading(format_args!("read {} from {from}", file.display()))
    }

    fn idled(&self, file: &Location) -> Result<Elapsed, Refusal> {
        match self.heard(format_args!("idle {}", file.display()))? {
            Recorded::Idled(quiet) => Ok(Elapsed::from(quiet)),
            other => Err(Refusal::from(other)),
        }
    }

    fn listed<Held>(&self, directory: &Location) -> Result<Vec<FileOf<Held>>, Refusal> {
        match self.heard(format_args!("list {}", directory.display()))? {
            Recorded::Listed(files) => Ok(files.into_iter().map(FileOf::from).collect()),
            other => Err(Refusal::from(other)),
        }
    }

    fn made(&self, directory: &Location) -> Result<Written, Refusal> {
        self.writing(format_args!("make {}", directory.display()))
    }

    fn wrote(&self, file: &Location, text: &Text) -> Result<Written, Refusal> {
        self.writing(format_args!("write {}:\n{text}", file.display()))
    }

    fn fetched(&self, statement: &Statement) -> Result<Vec<Vec<Value>>, Refusal> {
        match self.heard(format_args!("fetch {statement:?}"))? {
            Recorded::Rows(rows) => {
                Ok(rows.into_iter().map(|row| row.into_iter().map(Value::from).collect()).collect())
            }
            other => Err(Refusal::from(other)),
        }
    }

    fn committed(&self, statements: &[Statement]) -> Result<store_ports::Written, Refusal> {
        let told: Vec<String> = statements.iter().map(|statement| format!("commit {statement:?}")).collect();
        match self.heard(format_args!("{}", told.join("\n")))? {
            Recorded::Committed(rows) => Ok(store_ports::Written::new(rows)),
            other => Err(Refusal::from(other)),
        }
    }
}

impl From<Recorded> for Refusal {
    fn from(recorded: Recorded) -> Refusal {
        match recorded {
            Recorded::Refused(said) => Refusal::said(said.0),
            Recorded::Missing => Refusal::Missing,
            _ => Refusal::Unrecorded,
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
