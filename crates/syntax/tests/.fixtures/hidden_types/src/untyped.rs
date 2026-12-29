use serde_json::{Map, Value};
use store::Value as Stored;

pub struct Loose {
    held: Value,
    rest: Map<String, Value>,
    table: toml::de::DeTable<'static>,
    stored: Stored,
}

impl Loose {
    pub fn absent() -> Value {
        Value::Null
    }
}

mod boundary {
    pub struct Kept(serde_json::Value);
}

pub struct After(serde_json::Value);
