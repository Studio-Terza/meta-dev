use port_core::Protocol;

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

pub trait Cell: Sized {
    fn argument(self) -> Argument;

    fn read(value: Value) -> Result<Self, ColumnFailure>;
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

impl Cell for i64 {
    fn argument(self) -> Argument {
        Argument::Integer(self)
    }

    fn read(value: Value) -> Result<i64, ColumnFailure> {
        match value {
            Value::Integer(integer) => Ok(integer),
            Value::Null => Err(ColumnFailure::Absent),
            Value::Real(_) | Value::Text(_) | Value::Blob(_) => Err(ColumnFailure::Mistyped),
        }
    }
}

impl Cell for String {
    fn argument(self) -> Argument {
        Argument::Text(self)
    }

    fn read(value: Value) -> Result<String, ColumnFailure> {
        match value {
            Value::Text(text) => Ok(text),
            Value::Null => Err(ColumnFailure::Absent),
            Value::Integer(_) | Value::Real(_) | Value::Blob(_) => Err(ColumnFailure::Mistyped),
        }
    }
}

impl<Inner: Cell> Cell for Option<Inner> {
    fn argument(self) -> Argument {
        self.map_or(Argument::Null, Cell::argument)
    }

    fn read(value: Value) -> Result<Option<Inner>, ColumnFailure> {
        match value {
            Value::Null => Ok(None),
            Value::Integer(_) | Value::Real(_) | Value::Text(_) | Value::Blob(_) => Inner::read(value).map(Some),
        }
    }
}
