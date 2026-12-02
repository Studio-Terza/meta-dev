use std::sync::Mutex;

use invariants::Unpoisoned;

use super::op::OpName;
use super::snapshot::Snapshot;

#[must_use = "a run counts until it is finished"]
#[derive(Debug)]
pub struct Run {
    calls: Mutex<Snapshot>,
}

impl Run {
    pub fn root() -> Run {
        Run { calls: Mutex::default() }
    }

    pub fn finish(self) -> Snapshot {
        self.calls.into_inner().unpoisoned()
    }

    pub(crate) fn count(&self, name: OpName) {
        self.calls.lock().unpoisoned().count(name);
    }
}
