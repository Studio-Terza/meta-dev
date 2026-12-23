use std::error::Error;
use std::sync::{LockResult, PoisonError};
use std::{fmt, panic, thread};

pub trait Ignoring<Value, Failure>: Into<Result<Value, Failure>> {
    fn ignoring(self, _: impl Error) -> Option<Value> {
        self.into().into_iter().next()
    }
}

impl<Value, Failure> Ignoring<Value, Failure> for Result<Value, Failure> {}

#[derive(thiserror::Error, Debug)]
#[error("broken invariant: {0}")]
struct Broken<Named>(Named);

macro_rules! broken {
    ($named:expr) => {
        panic::panic_any(Broken($named).to_string())
    };
}

pub trait Holding<Value>: IntoIterator<Item = Value> + Sized {
    #[track_caller]
    fn holding(self, named: impl fmt::Display) -> Value {
        match self.into_iter().next() {
            Some(held) => held,
            None => broken!(named),
        }
    }
}

impl<Value> Holding<Value> for Option<Value> {}

impl<Value, Failure> Holding<Value> for Result<Value, Failure> {}

#[derive(thiserror::Error, Debug)]
enum Invariant {
    #[error("no thread panics while it holds a lock, so no lock is poisoned; were one, its state may be half-written")]
    LockNotPoisoned,
}

pub trait Unpoisoned<Guard>: Into<Result<Guard, PoisonError<Guard>>> {
    #[track_caller]
    fn unpoisoned(self) -> Guard {
        self.into().holding(Invariant::LockNotPoisoned)
    }
}

impl<Guard> Unpoisoned<Guard> for LockResult<Guard> {}

pub trait Rejoined<Value>: Into<thread::Result<Value>> {
    fn rejoined(self) -> Value {
        match self.into() {
            Ok(value) => value,
            Err(payload) => panic::resume_unwind(payload),
        }
    }
}

impl<Value> Rejoined<Value> for thread::Result<Value> {}
