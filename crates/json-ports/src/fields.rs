use std::collections::BTreeMap;

use file_ports::Text;
use invariants::Ignoring;
use serde::de::IgnoredAny;
use serde_json::value::RawValue;

use crate::provenance::{Ours, Provenance};
use crate::{Decode, Json, JsonFailure, Unread};

impl Provenance for Fields {
    type Origin = Ours;
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
#[serde(transparent)]
pub struct Raw(Box<RawValue>);

#[derive(Clone, Debug, Default, serde::Deserialize, serde::Serialize)]
#[serde(transparent)]
pub struct Fields(BTreeMap<Text, Raw>);

#[derive(Clone, Copy, Debug, PartialEq, serde::Deserialize)]
#[serde(transparent)]
pub struct Skipped(IgnoredAny);

#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(untagged)]
pub enum Lenient<Read> {
    Read(Read),
    Unread(Skipped),
}

impl Raw {
    pub fn decoded<Read: Decode>(&self) -> Result<Read, JsonFailure> {
        Json::read(&Text::from(self.0.get()))
    }
}

impl Fields {
    #[must_use]
    pub fn without(mut self, key: &Text) -> Fields {
        self.0.remove(key);
        self
    }
}

impl<Read> Lenient<Read> {
    pub fn read(&self) -> Option<&Read> {
        match self {
            Lenient::Read(read) => Some(read),
            Lenient::Unread(_skipped) => None,
        }
    }
}

impl<Read> From<Lenient<Read>> for Result<Read, Unread> {
    fn from(lenient: Lenient<Read>) -> Result<Read, Unread> {
        match lenient {
            Lenient::Read(read) => Ok(read),
            Lenient::Unread(_skipped) => Err(Unread),
        }
    }
}

impl<Read> Ignoring<Read, Unread> for Lenient<Read> {}
