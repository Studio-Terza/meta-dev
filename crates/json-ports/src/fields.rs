use std::collections::BTreeMap;

use serde_json::value::RawValue;

use crate::provenance::{Ours, Provenance};

#[derive(Clone, Debug, Default, serde::Deserialize, serde::Serialize)]
#[serde(transparent)]
pub struct Fields(BTreeMap<String, Box<RawValue>>);

impl Provenance for Fields {
    type Origin = Ours;
}

impl Fields {
    #[must_use]
    pub fn without(mut self, key: &str) -> Fields {
        self.0.remove(key);
        self
    }
}
