use std::collections::BTreeSet;
use std::fmt;

use rustdoc_types::{ItemEnum, ItemSummary};

use crate::scope::Scope;
use crate::{Documented, Place};

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Stray(Place);

impl Documented {
    const MEASURE: &'static str = "Measure";
    const OWN: u32 = 0;

    #[must_use]
    pub fn strays(&self) -> BTreeSet<Stray> {
        let foreign = |named: &&ItemSummary| named.crate_id != Documented::OWN;
        let strayed = self.doc.index.values().filter_map(|item| {
            let ItemEnum::Impl(written) = &item.inner else { return None };
            let worn = self.doc.paths.get(&written.trait_.as_ref()?.id).filter(foreign)?;
            (worn.path.last()? == Documented::MEASURE).then(|| Stray(Scope::place(item)))
        });
        strayed.collect()
    }
}

impl fmt::Display for Stray {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(formatter, "{}: a Measure outside pipeline; hold the counts, lists, sets and maps it joins", self.0)
    }
}
