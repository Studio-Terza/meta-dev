use std::collections::BTreeMap;
use std::mem;

use number_ports::Count;
use pipeline::Measure;

use super::op::{Op, OpName};

#[derive(newtype_derive::Measure, Clone, Debug, Default, PartialEq, Eq)]
pub struct Snapshot(BTreeMap<OpName, Count>);

#[derive(derive_more::Display, Clone, Copy, Debug, PartialEq, Eq)]
#[display("{name} {calls}")]
pub struct Counted {
    name: OpName,
    calls: Count,
}

impl Snapshot {
    #[must_use]
    pub fn calls<O: Op>(&self) -> Count {
        self.named(O::NAME)
    }

    #[must_use]
    pub fn named(&self, name: OpName) -> Count {
        self.0.get(&name).copied().unwrap_or_default()
    }

    pub fn iter(&self) -> impl Iterator<Item = Counted> + '_ {
        self.0.iter().map(|(name, calls)| Counted { name: *name, calls: *calls })
    }

    pub(crate) fn count(&mut self, name: OpName) {
        *self = mem::take(self).joined(Snapshot(Count::grouped([name])));
    }
}
