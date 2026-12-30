use std::collections::BTreeMap;

use serde::de::{Deserialize, Deserializer, IgnoredAny};
use serde_json::value::RawValue;

use crate::provenance::{Foreign, Ours, Provenance};
use crate::{Decode, JsonFailure};

impl Provenance for Fields {
    type Origin = Ours;
}

impl Provenance for Raw {
    type Origin = Foreign;
}

#[derive(Clone, Debug, serde::Deserialize, serde::Serialize)]
#[serde(transparent)]
pub struct Raw(Box<RawValue>);

#[derive(Clone, Debug, Default, serde::Deserialize, serde::Serialize)]
#[serde(transparent)]
pub struct Fields(BTreeMap<String, Raw>);

#[derive(Clone, Copy, Debug)]
pub struct Lenient;

#[derive(serde::Deserialize)]
#[serde(untagged)]
enum Known<Read> {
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

impl Lenient {
    pub fn known<'json, Held, Json>(json: Json) -> Result<Option<Held>, Json::Error>
    where
        Held: Deserialize<'json>,
        Json: Deserializer<'json>,
    {
        Ok(match Known::deserialize(json)? {
            Known::Read(read) => Some(read),
            Known::Unread(IgnoredAny) => None,
        })
    }
}
