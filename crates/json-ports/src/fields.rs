use std::collections::BTreeMap;

use invariants::Ignoring;
use serde::de::IgnoredAny;
use serde_json::value::RawValue;

use crate::provenance::{Ours, Provenance};
use crate::{Decode, JsonFailure, Unread};

impl Provenance for Fields {
    type Origin = Ours;
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
#[serde(transparent)]
pub struct Raw(Box<RawValue>);

#[derive(Clone, Debug, Default, serde::Deserialize, serde::Serialize)]
#[serde(transparent)]
pub struct Fields(BTreeMap<String, Raw>);

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(untagged)]
pub enum Lenient<Read> {
    Read(Read),
    Unread(IgnoredAny),
}

impl Raw {
    pub fn decoded<Read: Decode>(&self) -> Result<Read, JsonFailure> {
        Ok(serde_json::from_str(self.0.get())?)
    }
}

impl Fields {
    #[must_use]
    pub fn without(mut self, key: &str) -> Fields {
        self.0.remove(key);
        self
    }
}

impl<Read> Lenient<Read> {
    pub fn read(&self) -> Option<&Read> {
        match self {
            Lenient::Read(read) => Some(read),
            Lenient::Unread(IgnoredAny) => None,
        }
    }
}

impl<Read> From<Lenient<Read>> for Result<Read, Unread> {
    fn from(lenient: Lenient<Read>) -> Result<Read, Unread> {
        match lenient {
            Lenient::Read(read) => Ok(read),
            Lenient::Unread(IgnoredAny) => Err(Unread),
        }
    }
}

impl<Read> Ignoring<Read, Unread> for Lenient<Read> {}
