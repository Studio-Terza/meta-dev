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

pub trait IntoArgument {
    fn into_argument(self) -> Argument;
}

pub trait FromValue: Sized {
    fn from_value(value: Value) -> Result<Self, ColumnFailure>;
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

impl IntoArgument for i64 {
    fn into_argument(self) -> Argument {
        Argument::Integer(self)
    }
}

impl IntoArgument for String {
    fn into_argument(self) -> Argument {
        Argument::Text(self)
    }
}

impl<Inner: IntoArgument> IntoArgument for Option<Inner> {
    fn into_argument(self) -> Argument {
        self.map_or(Argument::Null, IntoArgument::into_argument)
    }
}

impl FromValue for i64 {
    fn from_value(value: Value) -> Result<i64, ColumnFailure> {
        match value {
            Value::Integer(integer) => Ok(integer),
            Value::Null => Err(ColumnFailure::Absent),
            Value::Real(_) | Value::Text(_) | Value::Blob(_) => Err(ColumnFailure::Mistyped),
        }
    }
}

impl<Inner: FromValue> FromValue for Option<Inner> {
    fn from_value(value: Value) -> Result<Option<Inner>, ColumnFailure> {
        match value {
            Value::Null => Ok(None),
            Value::Integer(_) | Value::Real(_) | Value::Text(_) | Value::Blob(_) => Inner::from_value(value).map(Some),
        }
    }
}

impl FromValue for String {
    fn from_value(value: Value) -> Result<String, ColumnFailure> {
        match value {
            Value::Text(text) => Ok(text),
            Value::Null => Err(ColumnFailure::Absent),
            Value::Integer(_) | Value::Real(_) | Value::Blob(_) => Err(ColumnFailure::Mistyped),
        }
    }
}
