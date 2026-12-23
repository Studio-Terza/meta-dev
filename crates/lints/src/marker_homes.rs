use std::collections::BTreeSet;
use std::sync::Arc;

use claims::{Anchor, Item, Kin, Kind, Mark, Named, Relation};
use file_ports::Text;
use graph::Program;
use workspace::Package;

use crate::finding::Finding;
use crate::rule::Rule;

#[derive(Debug)]
pub(crate) struct MarkerHomes;

#[derive(strum::Display, strum::EnumMessage, Clone, Debug)]
enum Handmade {
    #[strum(to_string = "impl {0} by hand", message = "derive it, or implement it in the crate that defines the trait")]
    Impl(Text),
}

impl MarkerHomes {
    pub(crate) fn judged(program: &Program, _: &[Arc<Package>]) -> Vec<Finding> {
        let graph = &program.graph;
        let held = graph.stated(Relation::Holds).filter(|row| graph.item(row.object).mark() == Some(Mark::Marker));
        let markers: BTreeSet<&Item> = held.map(|row| graph.item(row.subject)).collect();
        let worn = || graph.stated(Relation::Implements(Anchor::Known)).map(|row| (row, graph.item(row.object)));
        let derived = worn().filter(|(_row, item)| item.kind() == Kind::Macro);
        let written: BTreeSet<Named> = derived.map(|(_row, item)| Named::from(item)).collect();
        let away = worn().filter(|(row, item)| {
            let handmade = markers.contains(item) || written.contains(&Named::from(*item));
            item.kind() == Kind::Trait && handmade && item.kin(&graph.filing(row.file).krate) == Kin::Foreign
        });
        let found = away.map(|(row, item)| {
            Rule::MarkerHomes.found(&graph.filing(row.file).path, row.line, &Handmade::Impl(Text::from(item)))
        });
        found.collect()
    }
}
