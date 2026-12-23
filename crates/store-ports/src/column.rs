use std::error::Error;
use std::fmt::Display;
use std::str::FromStr;

use file_ports::Text;
use newtype::{Guarded, Inner, Newtype, Optional, Spelled, Stored, Validated};
use number_ports::{Count, Ordinal};

use crate::{Cause, ColumnFailure, Integer};

pub trait Columns: Sized {
    type Raw;

    fn from_raw(raw: Self::Raw) -> Result<Self, ColumnFailure>;
}

pub trait Column: Sized {
    type Raw;

    fn raw(&self) -> Self::Raw;

    fn from_raw(raw: Self::Raw) -> Result<Self, ColumnFailure>;
}

pub trait Encoding<Value> {
    type Raw;

    fn raw(value: &Value) -> Self::Raw;

    fn from_raw(raw: Self::Raw) -> Result<Value, ColumnFailure>;
}

pub trait Primitive: Into<Self::Raw> + TryFrom<Self::Raw, Error: Into<ColumnFailure>> {
    type Raw;
}

impl Primitive for Integer {
    type Raw = Integer;
}

impl Primitive for Text {
    type Raw = Text;
}

impl Primitive for Count {
    type Raw = Integer;
}

impl Primitive for Ordinal {
    type Raw = Integer;
}

impl<Value: Newtype<Inner: Primitive> + Clone> Encoding<Value> for Inner {
    type Raw = <Value::Inner as Primitive>::Raw;

    fn raw(value: &Value) -> Self::Raw {
        Clone::clone(value).taken().into()
    }

    fn from_raw(raw: Self::Raw) -> Result<Value, ColumnFailure> {
        Value::Inner::try_from(raw).map(Value::new).map_err(Into::into)
    }
}

impl<Value: Guarded<Inner: Primitive, Error: Error> + Clone> Encoding<Value> for Validated {
    type Raw = <Value::Inner as Primitive>::Raw;

    fn raw(value: &Value) -> Self::Raw {
        Clone::clone(value).taken().into()
    }

    fn from_raw(raw: Self::Raw) -> Result<Value, ColumnFailure> {
        let inner = Value::Inner::try_from(raw).map_err(Into::into)?;
        Value::try_new(inner).map_err(|refused| ColumnFailure::Refused(Cause::told(&refused)))
    }
}

impl<Value: Display + FromStr<Err: Error>> Encoding<Value> for Spelled {
    type Raw = Text;

    fn raw(value: &Value) -> Text {
        Text::told(value)
    }

    fn from_raw(raw: Text) -> Result<Value, ColumnFailure> {
        raw.as_ref().parse().map_err(|unknown| ColumnFailure::Misspelled(Cause::told(&unknown)))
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

impl<Value: Stored<Kind: Encoding<Value>>> Column for Value {
    type Raw = <Value::Kind as Encoding<Value>>::Raw;

    fn raw(&self) -> Self::Raw {
        Value::Kind::raw(self)
    }

    fn from_raw(raw: Self::Raw) -> Result<Value, ColumnFailure> {
        Value::Kind::from_raw(raw)
    }
}
