use std::iter::Sum;

use newtype::Count;
use newtype_derive::{Deserialize, Newtype, Serialize};
use pipeline::Measure;
use serde::Deserialize as _;
use serde::de::IntoDeserializer;

use crate::ColumnFailure;

#[derive(Newtype, Serialize, Deserialize, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[must_use = "a write receipt says how many rows the store changed; use it or do not ask for it"]
pub struct Written(Count);

impl Written {
    pub fn changed(rows: usize) -> Result<Written, ColumnFailure> {
        Count::deserialize(rows.into_deserializer()).map(Written)
    }
}

impl Sum for Written {
    fn sum<Receipts: Iterator<Item = Written>>(receipts: Receipts) -> Written {
        Written(Count::total(receipts.map(|receipt| receipt.0)))
    }
}
