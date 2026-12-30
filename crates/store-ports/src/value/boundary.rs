use std::fmt;

use newtype::Enumerated;
use port_derive::Protocol;
use serde::de::{DeserializeOwned, IntoDeserializer};

use crate::{Cause, Column, ColumnFailure};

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
