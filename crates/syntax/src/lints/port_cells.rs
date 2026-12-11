use std::collections::BTreeMap;
use std::sync::Arc;

use newtype::Wrapping;

use crate::afforded::Afforded;
use crate::claims::{Anchor, Grain, Item, Kind, Read, Relation};
use crate::finding::{Finding, Found};
use crate::workspace::{Charter, Package};

#[derive(Debug)]
pub(crate) struct PortCells;

impl PortCells {
    pub(crate) const HEADLINE: &'static str =
        "a cell's hidden mutation lives only in a port crate; elsewhere the state value is the cursor";

    const ROOTS: [&'static str; 3] = ["std", "core", "alloc"];
    const CELL: &'static str = "cell";
    const FIX: &'static str = "hold the value in the state that changes it, and move it with each step";

    fn celled(item: &Item) -> Option<&Item> {
        let rooted = PortCells::ROOTS.iter().any(|known| item.crated(Grain::Whole).shown() == *known);
        let under = item.spelled(Grain::Whole).first().is_some_and(|first| first == PortCells::CELL);
        (rooted && under).then_some(item)
    }

    pub(crate) fn judged(afforded: &Afforded<'_>, packages: &[Arc<Package>]) -> Vec<Finding> {
        let resolved = afforded.resolved();
        let ported: BTreeMap<String, Charter> =
            packages.iter().map(|package| (package.crate_name(), package.charter())).collect();
        let named = resolved.stated(Relation::Names(Anchor::Known));
        let written = named.filter(|row| resolved.item(row.subject).kinded(Kind::Module).is_some());
        let outside = written.filter(|row| {
            let filing = resolved.filing(row.file);
            let charter = ported.get(&filing.krate).copied().unwrap_or(Charter::Plain);
            charter != Charter::Port || filing.read != Read::Shipped
        });
        let cells = outside.filter_map(|row| PortCells::celled(resolved.item(row.object)).map(|_cell| row));
        cells
            .map(|row| {
                let found = Found::at(*row.line.inner(), "a cell from std::cell outside a port crate", PortCells::FIX);
                found.in_file(PortCells::HEADLINE, &resolved.filing(row.file).path)
            })
            .collect()
    }
}
