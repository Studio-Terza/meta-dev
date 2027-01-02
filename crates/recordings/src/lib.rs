use std::cell::RefCell;
use std::{fmt, vec};

use console_ports::Shown;
use dispatch_ports::{Call, Complained, Printed, Ran};
use file_ports::{Bytes, Location, Size, Text};
use machine::{Answerer, FileOf, Refusal, Written};
use newtype::{Count, Newtype};
use newtype_derive::Deserialize;
use store_ports::{Argument, Batch, Cause, Execute, Fetches, Query, Sql, StoreFailure, Value};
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
    #[serde(skip)]
    Unrecorded,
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

    fn next(&self) -> Recorded {
        self.answers.borrow_mut().next().map_or(Recorded::Unrecorded, |Answered(recorded)| recorded)
    }

    fn heard(&self, asked: fmt::Arguments<'_>) -> Recorded {
        self.noted(asked);
        self.next()
    }

    fn ending(&self, call: &Call) -> Result<Ran, Refusal> {
        match self.next() {
            Recorded::Succeeded(printed) => Ok(Ran::Succeeded(Printed::new(printed.0))),
            Recorded::Failed(printed) => Ok(Ran::Failed(Printed::new(printed.0), Complained::default())),
            Recorded::Overdue => Ok(Ran::Overdue),
            other => Err(other.refused(format_args!("run {call}"))),
        }
    }

    fn reading(&self, asked: fmt::Arguments<'_>) -> Result<Bytes, Refusal> {
        match self.heard(asked) {
            Recorded::Read(text) => Ok(Bytes::new(text.0.into_bytes())),
            other => Err(other.refused(asked)),
        }
    }

    fn writing(&self, asked: fmt::Arguments<'_>) -> Result<Written, Refusal> {
        match self.heard(asked) {
            Recorded::Written => Ok(Written),
            other => Err(other.refused(asked)),
        }
    }
}

impl Recorded {
    fn refused(self, asked: fmt::Arguments<'_>) -> Refusal {
        match self {
            Recorded::Refused(said) => Refusal::said(said.0),
            Recorded::Missing => Refusal::said(format_args!("{asked}: it does not exist")),
            _ => Refusal::said(format_args!("{asked}: nothing was recorded")),
        }
    }
}

impl Answerer for Recordings {
    fn ran(&self, calls: &[Call]) -> Result<Vec<Ran>, Refusal> {
        let now = Wall::now();
        let within = |call: &Call| Seconds::from(call.deadline(now).left(now));
        let told: Vec<String> = calls.iter().map(|call| format!("\n+{} {call}", within(call))).collect();
        self.noted(format_args!("run {} at once{}", calls.len(), told.concat()));
        calls.iter().map(|call| self.ending(call)).collect()
    }

    fn read(&self, file: &Location) -> Result<Bytes, Refusal> {
        self.reading(format_args!("read {}", file.display()))
    }

    fn read_from(&self, file: &Location, from: Size) -> Result<Bytes, Refusal> {
        self.reading(format_args!("read {} from {from}", file.display()))
    }

    fn idled(&self, file: &Location) -> Result<Option<Elapsed>, Refusal> {
        let asked = format!("idle {}", file.display());
        match self.heard(format_args!("{asked}")) {
            Recorded::Idled(quiet) => Ok(Some(Elapsed::from(quiet))),
            Recorded::Missing => Ok(None),
            other => Err(other.refused(format_args!("{asked}"))),
        }
    }

    fn listed<Held>(&self, directory: &Location) -> Result<Vec<FileOf<Held>>, Refusal> {
        let asked = format!("list {}", directory.display());
        match self.heard(format_args!("{asked}")) {
            Recorded::Listed(files) => Ok(files.into_iter().map(FileOf::from).collect()),
            other => Err(other.refused(format_args!("{asked}"))),
        }
    }

    fn made(&self, directory: &Location) -> Result<Written, Refusal> {
        self.writing(format_args!("make {}", directory.display()))
    }

    fn wrote(&self, file: &Location, text: &Text) -> Result<Written, Refusal> {
        self.writing(format_args!("write {}:\n{text}", file.display()))
    }

    fn fetched<Q: Query>(&self, query: &Q) -> Result<Q::Rows, Refusal> {
        Ok(query.rows(&mut &*self)?)
    }

    fn committed<B: Batch>(&self, batch: &B) -> Result<store_ports::Written, Refusal> {
        let _noted = batch.written(&mut &*self)?;
        match self.next() {
            Recorded::Committed(rows) => Ok(store_ports::Written::new(rows)),
            other => Err(other.refused(format_args!("commit"))),
        }
    }
}

impl Fetches for &Recordings {
    fn fetched(&mut self, sql: Sql, arguments: &[Argument]) -> Result<Vec<Vec<Value>>, StoreFailure> {
        match self.heard(format_args!("fetch {sql:?} {arguments:?}")) {
            Recorded::Rows(rows) => {
                Ok(rows.into_iter().map(|row| row.into_iter().map(Value::from).collect()).collect())
            }
            other => Err(StoreFailure::Statement(Cause::told(&other.refused(format_args!("fetch"))))),
        }
    }
}

impl Execute for &Recordings {
    fn executed(&mut self, sql: Sql, arguments: &[Argument]) -> Result<store_ports::Written, StoreFailure> {
        self.noted(format_args!("commit {sql:?} {arguments:?}"));
        Ok(store_ports::Written::default())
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
