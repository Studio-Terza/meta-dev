use file_ports::Text;
use newtype_derive::{Deserialize, Newtype};
use number_ports::{Count, Ordinal, Unnumbered};
use port_derive::Protocol;

use crate::ColumnFailure;

#[derive(Newtype, Deserialize, derive_more::Debug, Clone, Copy, PartialEq, Eq)]
#[debug("{_0}")]
pub struct Integer(i64);

#[derive(Protocol, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
#[protocol(name = "sql")]
#[serde(untagged)]
pub enum Value {
    Null,
    Integer(Integer),
    Text(Text),
}

pub trait Raw: Into<Value> {
    fn read(value: Value) -> Result<Self, ColumnFailure>;
}

impl From<Count> for Integer {
    fn from(counted: Count) -> Integer {
        Integer(i64::from(counted))
    }
}

impl From<Ordinal> for Integer {
    fn from(last: Ordinal) -> Integer {
        Integer::from(Count::from(last))
    }
}

impl TryFrom<Integer> for Count {
    type Error = Unnumbered;

    fn try_from(stored: Integer) -> Result<Count, Unnumbered> {
        usize::try_from(stored.0).map(Count::new).map_err(|_unfit| Unnumbered)
    }
}

impl TryFrom<Integer> for Ordinal {
    type Error = Unnumbered;

    fn try_from(stored: Integer) -> Result<Ordinal, Unnumbered> {
        Count::try_from(stored).and_then(Ordinal::try_from)
    }
}

impl From<Integer> for Value {
    fn from(stored: Integer) -> Value {
        Value::Integer(stored)
    }
}

impl From<Text> for Value {
    fn from(stored: Text) -> Value {
        Value::Text(stored)
    }
}

impl<Held: Raw> From<Option<Held>> for Value {
    fn from(stored: Option<Held>) -> Value {
        stored.map_or(Value::Null, Held::into)
    }
}

impl Raw for Integer {
    fn read(value: Value) -> Result<Integer, ColumnFailure> {
        match value {
            Value::Integer(stored) => Ok(stored),
            Value::Null => Err(ColumnFailure::Absent),
            Value::Text(_) => Err(ColumnFailure::Mistyped),
        }
    }
}

impl Raw for Text {
    fn read(value: Value) -> Result<Text, ColumnFailure> {
        match value {
            Value::Text(stored) => Ok(stored),
            Value::Null => Err(ColumnFailure::Absent),
            Value::Integer(_) => Err(ColumnFailure::Mistyped),
        }
    }
}

impl<Held: Raw> Raw for Option<Held> {
    fn read(value: Value) -> Result<Option<Held>, ColumnFailure> {
        match value {
            Value::Null => Ok(None),
            Value::Integer(_) | Value::Text(_) => Held::read(value).map(Some),
        }
    }
}
