use std::fmt;

use json_derive::Foreign;
use json_ports::{Encode, Json};
use newtype::Enumerated;
use serde::de::{DeserializeOwned, IntoDeserializer};

use crate::{Cause, Column, ColumnFailure};

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    Null,
    Integer(i64),
    Real(f64),
    Text(String),
    Blob(Vec<u8>),
}

#[derive(Foreign, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
#[serde(untagged)]
pub enum Argument {
    Null,
    Integer(i64),
    Text(String),
}

impl Argument {
    pub fn written(column: &(impl Column + Encode)) -> Result<Argument, ColumnFailure> {
        let read = Json::Compact.written(column).and_then(|spelled| spelled.decoded::<Json, Argument>());
        read.map_err(|refused| ColumnFailure::Refused(Cause::told(&refused)))
    }
}

pub trait StorageClass: Sized {
    fn held(value: Value) -> Result<Self, ColumnFailure>;
}

#[derive(Debug)]
pub struct Integral(i64);

#[derive(Debug)]
pub struct Textual(String);

impl StorageClass for Integral {
    fn held(value: Value) -> Result<Integral, ColumnFailure> {
        match value {
            Value::Integer(integer) => Ok(Integral(integer)),
            Value::Null => Err(ColumnFailure::Absent),
            Value::Text(_) | Value::Real(_) | Value::Blob(_) => Err(ColumnFailure::Mistyped),
        }
    }
}

impl StorageClass for Textual {
    fn held(value: Value) -> Result<Textual, ColumnFailure> {
        match value {
            Value::Text(text) => Ok(Textual(text)),
            Value::Null => Err(ColumnFailure::Absent),
            Value::Integer(_) | Value::Real(_) | Value::Blob(_) => Err(ColumnFailure::Mistyped),
        }
    }
}

impl Integral {
    pub fn read<Held: Column<Raw = Integral> + DeserializeOwned>(self) -> Result<Held, ColumnFailure> {
        Held::deserialize(self.0.into_deserializer())
    }
}

impl Textual {
    pub fn read<Held: Column<Raw = Textual> + DeserializeOwned>(self) -> Result<Held, ColumnFailure> {
        Held::deserialize(self.0.into_deserializer())
    }

    pub fn named<Named: Column<Raw = Textual> + Enumerated + Copy + fmt::Display>(
        self,
    ) -> Result<Named, ColumnFailure> {
        let named = Named::VARIANTS.iter().find(|variant| variant.to_string() == self.0);
        named.copied().ok_or_else(|| ColumnFailure::Misspelled(Cause::told(&self.0)))
    }
}
