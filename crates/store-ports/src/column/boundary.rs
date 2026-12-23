use std::error::Error;
use std::fmt::Display;
use std::str::FromStr;

use file_ports::Text;
use newtype::{Guarded, Inner, Newtype, Optional, Spelled, Stored, Validated, Wrapping};
use number_ports::{Count, Ordinal, Unnumbered};

use crate::Cause;

#[derive(Debug, thiserror::Error)]
pub enum ColumnFailure {
    #[error("a stored number does not fit its column's type: {0}")]
    Unfit(#[source] Unnumbered),
    #[error("a stored spelling names nothing of its column's type: {0}")]
    Misspelled(#[source] Cause),
    #[error("a stored column its row needs is null")]
    Absent,
    #[error("a stored value is not of its column's storage type")]
    Mistyped,
    #[error("a stored value fails its column type's check: {0}")]
    Refused(#[source] Cause),
}

pub trait Encoding<Value> {
    type Raw;

    fn raw(value: &Value) -> Self::Raw;

    fn from_raw(raw: Self::Raw) -> Result<Value, ColumnFailure>;
}

pub trait Primitive: Sized {
    type Raw;

    fn into_raw(self) -> Self::Raw;

    fn read<Made>(raw: Self::Raw, made: impl FnOnce(Self) -> Made) -> Result<Made, ColumnFailure>;
}

impl<Value: Newtype<Inner: Primitive> + Clone> Encoding<Value> for Inner {
    type Raw = <Value::Inner as Primitive>::Raw;

    fn raw(value: &Value) -> Self::Raw {
        Clone::clone(value).taken().into_raw()
    }

    fn from_raw(raw: Self::Raw) -> Result<Value, ColumnFailure> {
        Value::Inner::read(raw, Value::new)
    }
}

impl<Value> Encoding<Value> for Validated
where
    Value: Guarded<Inner: Primitive, Error: Error + Send + Sync + 'static> + Clone,
{
    type Raw = <Value::Inner as Primitive>::Raw;

    fn raw(value: &Value) -> Self::Raw {
        Clone::clone(value).taken().into_raw()
    }

    fn from_raw(raw: Self::Raw) -> Result<Value, ColumnFailure> {
        Value::Inner::read(raw, Value::try_new)?.map_err(|refused| ColumnFailure::Refused(Cause::told(&refused)))
    }
}

impl<Value: Display + FromStr<Err: Error + Send + Sync + 'static>> Encoding<Value> for Spelled {
    type Raw = String;

    fn raw(value: &Value) -> String {
        value.to_string()
    }

    fn from_raw(raw: String) -> Result<Value, ColumnFailure> {
        raw.parse().map_err(|unknown| ColumnFailure::Misspelled(Cause::told(&unknown)))
    }
}

impl<Value: Column> Encoding<Option<Value>> for Optional {
    type Raw = Option<Value::Raw>;

    fn raw(value: &Option<Value>) -> Option<Value::Raw> {
        value.as_ref().map(Value::raw)
    }

    fn from_raw(raw: Option<Value::Raw>) -> Result<Option<Value>, ColumnFailure> {
        raw.map(Value::from_raw).transpose()
    }
}

impl Primitive for i64 {
    type Raw = i64;

    fn into_raw(self) -> i64 {
        self
    }

    fn read<Made>(raw: i64, made: impl FnOnce(i64) -> Made) -> Result<Made, ColumnFailure> {
        Ok(made(raw))
    }
}

impl Primitive for String {
    type Raw = String;

    fn into_raw(self) -> String {
        self
    }

    fn read<Made>(raw: String, made: impl FnOnce(String) -> Made) -> Result<Made, ColumnFailure> {
        Ok(made(raw))
    }
}

impl Primitive for Text {
    type Raw = String;

    fn into_raw(self) -> String {
        String::from(self)
    }

    fn read<Made>(raw: String, made: impl FnOnce(Text) -> Made) -> Result<Made, ColumnFailure> {
        Ok(made(Text::new(raw)))
    }
}

impl Primitive for Ordinal {
    type Raw = i64;

    fn into_raw(self) -> i64 {
        Count::from(self).into_raw()
    }

    fn read<Made>(raw: i64, made: impl FnOnce(Ordinal) -> Made) -> Result<Made, ColumnFailure> {
        Count::read(raw, Ordinal::try_from)?.map(made).map_err(ColumnFailure::Unfit)
    }
}

impl Primitive for Count {
    type Raw = i64;

    fn into_raw(self) -> i64 {
        i64::try_from(self.taken()).into_iter().next().unwrap_or(i64::MAX)
    }

    fn read<Made>(raw: i64, made: impl FnOnce(Count) -> Made) -> Result<Made, ColumnFailure> {
        usize::try_from(raw).map(Count::new).map(made).map_err(|_unfit| ColumnFailure::Unfit(Unnumbered))
    }
}

pub trait Column: Sized {
    type Raw;

    fn raw(&self) -> Self::Raw;

    fn from_raw(raw: Self::Raw) -> Result<Self, ColumnFailure>;
}

impl<Value: Stored<Kind: Encoding<Value>>> Column for Value {
    type Raw = <Value::Kind as Encoding<Value>>::Raw;

    fn raw(&self) -> Self::Raw {
        Value::Kind::raw(self)
    }

    fn from_raw(raw: Self::Raw) -> Result<Value, ColumnFailure> {
        Value::Kind::from_raw(raw)
    }
}
