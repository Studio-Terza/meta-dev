use std::collections::BTreeMap;
use std::fmt;

use super::calls::Calls;
use super::op::OpName;

#[derive(Debug, PartialEq, Eq)]
pub struct Snapshot(BTreeMap<OpName, Calls>);

impl Snapshot {
    pub(crate) fn of(calls: BTreeMap<OpName, Calls>) -> Snapshot {
        Snapshot(calls)
    }
}

impl fmt::Display for Snapshot {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let counted: Vec<String> = self.0.iter().map(|(name, calls)| format!("{name} {calls}")).collect();
        formatter.write_str(&counted.join(", "))
    }
}
