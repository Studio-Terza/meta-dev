use port_derive::Protocol;

use crate::ColumnFailure;

#[derive(Protocol, Clone, Debug, PartialEq)]
#[protocol(name = "sql")]
pub enum Value {
    Null,
    Integer(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}

#[derive(Protocol, Clone, Debug, PartialEq, Eq)]
#[protocol(name = "sql")]
pub enum Argument {
    Null,
    Integer(i64),
    Text(String),
}

pub trait Bind {
    type Bound;

    fn null() -> Self::Bound;

    fn integer(integer: i64) -> Self::Bound;

    fn text(text: String) -> Self::Bound;
}

pub trait FromValue: Sized {
    fn null() -> Result<Self, ColumnFailure> {
        Err(ColumnFailure::Absent)
    }

    fn integer(_integer: i64) -> Result<Self, ColumnFailure> {
        Err(ColumnFailure::Mistyped)
    }

    fn text(_text: String) -> Result<Self, ColumnFailure> {
        Err(ColumnFailure::Mistyped)
    }
}

impl Argument {
    #[must_use]
    pub fn bound<Binding: Bind>(self) -> Binding::Bound {
        match self {
            Argument::Null => Binding::null(),
            Argument::Integer(integer) => Binding::integer(integer),
            Argument::Text(text) => Binding::text(text),
        }
    }
}

impl Value {
    pub(crate) fn read<Column: FromValue>(self) -> Result<Column, ColumnFailure> {
        match self {
            Value::Null => Column::null(),
            Value::Integer(integer) => Column::integer(integer),
            Value::Text(text) => Column::text(text),
            Value::Real(_) | Value::Blob(_) => Err(ColumnFailure::Mistyped),
        }
    }
}

impl FromValue for i64 {
    fn integer(integer: i64) -> Result<i64, ColumnFailure> {
        Ok(integer)
    }
}

impl FromValue for String {
    fn text(text: String) -> Result<String, ColumnFailure> {
        Ok(text)
    }
}

impl<Inner: FromValue> FromValue for Option<Inner> {
    fn null() -> Result<Option<Inner>, ColumnFailure> {
        Ok(None)
    }

    fn integer(integer: i64) -> Result<Option<Inner>, ColumnFailure> {
        Inner::integer(integer).map(Some)
    }

    fn text(text: String) -> Result<Option<Inner>, ColumnFailure> {
        Inner::text(text).map(Some)
    }
}
