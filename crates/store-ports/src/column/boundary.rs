use std::num::{NonZeroU32, TryFromIntError};

use newtype::Count;
use serde::Deserialize;
use serde::de::IntoDeserializer;

use crate::{Argument, Cause};

#[derive(Debug, thiserror::Error)]
pub enum ColumnFailure {
    #[error("a stored number does not fit its column's type: {0}")]
    Unfit(#[source] TryFromIntError),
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

    fn argument(&self) -> Argument;

    fn from_raw(raw: Self::Raw) -> Result<Self, ColumnFailure>;
}

impl<Value: Column> Column for Option<Value> {
    type Raw = Option<Value::Raw>;

    fn argument(&self) -> Argument {
        self.as_ref().map_or(Argument::Null, Value::argument)
    }

    fn from_raw(raw: Option<Value::Raw>) -> Result<Option<Value>, ColumnFailure> {
        raw.map(Value::from_raw).transpose()
    }
}

impl Column for i64 {
    type Raw = i64;

    fn argument(&self) -> Argument {
        Argument::Integer(*self)
    }

    fn from_raw(raw: i64) -> Result<i64, ColumnFailure> {
        Ok(raw)
    }
}

impl Column for String {
    type Raw = String;

    fn argument(&self) -> Argument {
        Argument::Text(self.clone())
    }

    fn from_raw(raw: String) -> Result<String, ColumnFailure> {
        Ok(raw)
    }
}

impl Column for u32 {
    type Raw = i64;

    fn argument(&self) -> Argument {
        Argument::Integer(i64::from(*self))
    }

    fn from_raw(raw: i64) -> Result<u32, ColumnFailure> {
        u32::try_from(raw).map_err(ColumnFailure::Unfit)
    }
}

impl Column for Count {
    type Raw = i64;

    fn argument(&self) -> Argument {
        Argument::Text(self.to_string())
    }

    fn from_raw(raw: i64) -> Result<Count, ColumnFailure> {
        let read: Result<Count, serde::de::value::Error> = Count::deserialize(raw.into_deserializer());
        read.map_err(|negative| ColumnFailure::Refused(Cause::told(&negative)))
    }
}

impl Column for NonZeroU32 {
    type Raw = i64;

    fn argument(&self) -> Argument {
        Argument::Integer(i64::from(self.get()))
    }

    fn from_raw(raw: i64) -> Result<NonZeroU32, ColumnFailure> {
        u32::try_from(raw).and_then(NonZeroU32::try_from).map_err(ColumnFailure::Unfit)
    }
}
