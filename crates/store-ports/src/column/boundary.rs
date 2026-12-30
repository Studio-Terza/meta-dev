use std::fmt;

use file_ports::Size;
use newtype::Count;
use serde::{de, ser};
use timer_ports::Milliseconds;

use crate::{Argument, Cause, Integral};

#[derive(Debug, thiserror::Error)]
pub enum ColumnFailure {
    #[error("a stored spelling names nothing of its column's type: {0}")]
    Misspelled(#[source] Cause),
    #[error("a stored column its row needs is null")]
    Absent,
    #[error("a stored value is not of its column's storage type")]
    Mistyped,
    #[error("a stored value fails its column type's check: {0}")]
    Refused(#[source] Cause),
}

pub trait Column: Sized {
    type Raw;

    fn argument(&self) -> Result<Argument, ColumnFailure>;

    fn from_raw(raw: Self::Raw) -> Result<Self, ColumnFailure>;
}

impl de::Error for ColumnFailure {
    fn custom<Told: fmt::Display>(told: Told) -> ColumnFailure {
        ColumnFailure::Refused(Cause::told(&told))
    }
}

impl ser::Error for ColumnFailure {
    fn custom<Told: fmt::Display>(told: Told) -> ColumnFailure {
        ColumnFailure::Refused(Cause::told(&told))
    }
}

impl<Value: Column> Column for Option<Value> {
    type Raw = Option<Value::Raw>;

    fn argument(&self) -> Result<Argument, ColumnFailure> {
        self.as_ref().map_or(Ok(Argument::Null), Value::argument)
    }

    fn from_raw(raw: Option<Value::Raw>) -> Result<Option<Value>, ColumnFailure> {
        raw.map(Value::from_raw).transpose()
    }
}

impl Column for Count {
    type Raw = Integral;

    fn argument(&self) -> Result<Argument, ColumnFailure> {
        Argument::written(self)
    }

    fn from_raw(raw: Integral) -> Result<Count, ColumnFailure> {
        raw.read()
    }
}

impl Column for Size {
    type Raw = Integral;

    fn argument(&self) -> Result<Argument, ColumnFailure> {
        Argument::written(self)
    }

    fn from_raw(raw: Integral) -> Result<Size, ColumnFailure> {
        raw.read()
    }
}

impl Column for Milliseconds {
    type Raw = Integral;

    fn argument(&self) -> Result<Argument, ColumnFailure> {
        Argument::written(self)
    }

    fn from_raw(raw: Integral) -> Result<Milliseconds, ColumnFailure> {
        raw.read()
    }
}
