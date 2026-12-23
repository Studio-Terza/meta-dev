use std::sync::{LockResult, PoisonError};
use std::{fmt, panic, thread};

pub trait Ignore: Copy + fmt::Display {}

pub trait Ignoring<Value, Failure>: Into<Result<Value, Failure>> {
    fn ignoring(self, _: impl Ignore) -> Option<Value> {
        self.into().into_iter().next()
    }
}

impl<Value, Failure> Ignoring<Value, Failure> for Result<Value, Failure> {}

#[derive(derive_more::Display, Debug)]
#[display("broken invariant: {_0}")]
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

#[macro_export]
macro_rules! invariants {
    ($(#[$meta:meta])* $vis:vis enum $name:ident { $($variant:ident => $said:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        $vis enum $name {
            $($variant),+
        }

        impl ::core::fmt::Display for $name {
            fn fmt(&self, formatter: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                match self {
                    $(Self::$variant => formatter.write_str($said)),+
                }
            }
        }
    };
}

#[macro_export]
macro_rules! ignored {
    ($(#[$meta:meta])* $vis:vis enum $name:ident { $($variant:ident => $said:literal),+ $(,)? }) => {
        $crate::invariants! { $(#[$meta])* $vis enum $name { $($variant => $said),+ } }

        impl $crate::Ignore for $name {}
    };
}

invariants! {
    enum Invariant {
        LockNotPoisoned =>
            "no thread panics while it holds a lock, so no lock is poisoned; were one, its state may be half-written",
    }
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
