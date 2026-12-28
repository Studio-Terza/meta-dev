use std::collections::BTreeMap;
use std::fmt;

use crate::Json;
use crate::provenance::{Ours, Provenance};

pub trait Shaped {
    fn schema() -> Schema;
}

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Schema {
    String,
    Integer,
    Null,
    Array {
        items: Box<Schema>,
    },
    Object {
        properties: BTreeMap<&'static str, Schema>,
        required: Vec<&'static str>,
    },
    #[serde(untagged)]
    Either {
        #[serde(rename = "anyOf")]
        either: Vec<Schema>,
    },
    #[serde(untagged)]
    Word {
        #[serde(rename = "enum")]
        words: Vec<String>,
    },
}

impl Schema {
    #[must_use]
    pub fn object(properties: BTreeMap<&'static str, Schema>) -> Schema {
        Schema::Object { required: properties.keys().copied().collect(), properties }
    }
}

impl Provenance for Schema {
    type Origin = Ours;
}

impl fmt::Display for Schema {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&Json::Compact.written(self).map_err(|_unwritten| fmt::Error)?)
    }
}

impl Shaped for String {
    fn schema() -> Schema {
        Schema::String
    }
}

impl Shaped for u32 {
    fn schema() -> Schema {
        Schema::Integer
    }
}

impl Shaped for usize {
    fn schema() -> Schema {
        Schema::Integer
    }
}

impl<Item: Shaped> Shaped for Vec<Item> {
    fn schema() -> Schema {
        Schema::Array { items: Box::new(Item::schema()) }
    }
}

impl<Item: Shaped> Shaped for Option<Item> {
    fn schema() -> Schema {
        Schema::Either { either: vec![Item::schema(), Schema::Null] }
    }
}
