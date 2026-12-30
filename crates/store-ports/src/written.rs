use newtype::Count;
use newtype_derive::{Deserialize, Newtype, Serialize};
use serde::Deserialize as _;
use serde::de::IntoDeserializer;

use crate::ColumnFailure;

pipeline::measured! {
    #[derive(Newtype, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    #[must_use = "a write receipt says how many rows the store changed; use it or do not ask for it"]
    pub struct Written(Count);
}

impl Written {
    pub fn changed(rows: usize) -> Result<Written, ColumnFailure> {
        Count::deserialize(rows.into_deserializer()).map(Written)
    }
}
