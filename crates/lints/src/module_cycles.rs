use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use claims::{Grain, Item, Known, Line, Named};
use file_ports::{Joint, Location, Text};
use graph::Program;
use pipeline::{Edges, Measure};
use workspace::Package;

use crate::finding::Finding;
use crate::rule::Rule;
use crate::used::{Crossing, Spot, Use};

#[derive(Debug)]
pub(crate) struct ModuleCycles;

#[derive(newtype_derive::Measure, Debug, Default)]
struct Crossings<'graph>(BTreeMap<Crossing, Vec<Spot<'graph>>>);

#[derive(strum::Display, strum::EnumMessage, Clone, Debug)]
enum Cyclic {
    #[strum(
        to_string = "modules {modules} import each other: {uses}",
        message = "move what they share into a module that names neither, or split the crate along the cycle"
    )]
    Modules { modules: Text, uses: Text },
}

#[derive(strum::Display, Clone, Debug)]
enum Naming<'graph> {
    #[strum(to_string = "{from} names {to} at {path}:{line}")]
    Edge { from: Text, to: Text, path: &'graph Location, line: Line },
}

impl ModuleCycles {
    pub(crate) fn judged(program: &Program, _: &[Arc<Package>]) -> Vec<Finding> {
        let used = Use::every(program).filter_map(|held| {
            let crossing = Crossings(BTreeMap::from([(held.crossing()?, vec![held.spot()])]));
            Some(BTreeMap::from([(held.subject.crated(Grain::Rooted), crossing)]))
        });
        let crates: BTreeMap<Item, Crossings<'_>> = Measure::total(used);
        crates.values().flat_map(Crossings::cycles).collect()
    }
}

impl Crossings<'_> {
    fn cycles(&self) -> Vec<Finding> {
        let held = &self.0;
        let edges: Edges<&Vec<Named>, &Vec<Named>> =
            Edges::total(held.keys().map(|edge| Edges::edge(&edge.from, &edge.to)));
        let reaches: BTreeMap<&Vec<Named>, BTreeSet<&&Vec<Named>>> = edges
            .nodes()
            .map(|module| (*module, edges.reachable(edges.targets(module).into_iter().flatten())))
            .collect();
        let looped = reaches.iter().filter(|(module, reached)| reached.contains(*module));
        let cycles: BTreeSet<Vec<&Vec<Named>>> = looped
            .map(|(module, reached)| {
                let back = |other: &&&&Vec<Named>| reaches.get(***other).is_some_and(|known| known.contains(module));
                reached.iter().filter(back).map(|other| **other).collect()
            })
            .collect();
        cycles.iter().filter_map(|cycle| self.finding(cycle)).collect()
    }

    fn finding(&self, cycle: &[&Vec<Named>]) -> Option<Finding> {
        let shown = |module: &[Named]| {
            let steps = [Text::told(&Known::Crate)].into_iter().chain(module.iter().map(Text::from));
            Joint::Path.joining(steps)
        };
        let between = |module: &&Vec<Named>| {
            let from = Vec::clone(module);
            cycle.iter().map(move |to| Crossing { from: from.clone(), to: Vec::clone(to) })
        };
        let closing = || cycle.iter().flat_map(between).filter_map(|edge| self.0.get_key_value(&edge));
        let inside = || closing().filter_map(|(edge, spots)| Some((edge, spots.first()?)));
        let uses = inside().map(|(edge, spot)| Naming::Edge {
            from: shown(&edge.from),
            to: shown(&edge.to),
            path: spot.path,
            line: spot.line,
        });
        let cyclic = Cyclic::Modules {
            modules: Joint::Listed.joining(cycle.iter().map(|module| shown(module))),
            uses: Joint::Listed.joining(uses),
        };
        inside().next().map(|(_edge, spot)| Rule::ModuleCycles.found(spot.path, spot.line, &cyclic))
    }
}
