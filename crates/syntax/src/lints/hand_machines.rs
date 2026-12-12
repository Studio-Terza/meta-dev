use std::collections::BTreeMap;
use std::sync::Arc;

use file_ports::Location;
use pipeline::Measure;

use crate::afforded::Afforded;
use crate::claims::{Grain, Item};
use crate::finding::{Finding, Found};
use crate::resolved::{Id, Resolved};
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) struct HandMachines;

#[derive(Clone, Debug)]
struct Written {
    path: Arc<Location>,
    line: usize,
}

impl HandMachines {
    pub(crate) const HEADLINE: &'static str =
        "a machine's edges, states and maps are derived; only the machine crate implements its traits by hand";

    const HOME: &'static str = "machine";
    const FIX: &'static str = "derive it: Edge and State name their plain step function, Keyed writes each map, Next drives a \
         branch, and Request spells a command";

    pub(crate) fn judged(afforded: &Afforded<'_>, _: &[Arc<Package>]) -> Vec<Finding> {
        let resolved = afforded.resolved();
        let hands = afforded.owners().flat_map(|owned| {
            let outside = HandMachines::outside(resolved, owned.owner);
            owned
                .members
                .iter()
                .filter_map(|member| {
                    let worn = outside.and_then(|_elsewhere| afforded.shown(member.method))?;
                    let homed = HandMachines::homed(worn)?;
                    let written = Written { path: Arc::clone(&member.path), line: member.line };
                    Some(BTreeMap::from([((owned.owner, homed.shown().to_owned()), vec![written])]))
                })
                .collect::<Vec<BTreeMap<(Id, String), Vec<Written>>>>()
        });
        let impls: BTreeMap<(Id, String), Vec<Written>> = Measure::total(hands);
        impls
            .iter()
            .filter_map(|((_owner, worn), written)| {
                let first = written.iter().min_by_key(|held| held.line)?;
                let said = format_args!("hand-written impl {worn}");
                Some(Found::at(first.line, said, HandMachines::FIX).in_file(HandMachines::HEADLINE, &first.path))
            })
            .collect()
    }

    fn outside(resolved: &Resolved, owner: Id) -> Option<&Item> {
        let held = resolved.item(owner);
        let home = held.crated(Grain::Whole).shown() == HandMachines::HOME;
        (!home).then_some(held)
    }

    fn homed(worn: &Item) -> Option<&Item> {
        let home = worn.crated(Grain::Whole).shown() == HandMachines::HOME;
        home.then_some(worn)
    }
}
