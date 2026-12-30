use std::collections::BTreeMap;
use std::sync::Mutex;

use invariants::Unpoisoned;
use newtype::Count;
use pipeline::Measure;

use super::op::OpName;
use super::snapshot::Snapshot;

#[must_use = "a run counts until it is finished"]
#[derive(Debug)]
pub struct Run {
    calls: Mutex<BTreeMap<OpName, Count>>,
}

impl Run {
    pub fn root() -> Run {
        Run { calls: Mutex::default() }
    }

    #[must_use]
    pub fn finish(self) -> Snapshot {
        Snapshot::of(self.calls.into_inner().unpoisoned())
    }

    pub(crate) fn count(&self, name: OpName) {
        self.calls.lock().unpoisoned().joining(BTreeMap::from([(name, Count::ONE)]));
    }
}
