use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use file_ports::{Location, Text};
use pipeline::{Edges, Measure};

use crate::claims::{Anchor, Grain, Item, Kin, Kind, Relation};
use crate::finding::{Finding, Line};
use crate::known::Known;
use crate::named::Named;
use crate::program::Program;
use crate::rule::Rule;
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) struct ModuleCycles;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Spot<'graph> {
    path: &'graph Arc<Location>,
    line: Line,
}

#[derive(Clone, Copy, Debug)]
struct Use<'graph> {
    from: &'graph Item,
    to: &'graph Item,
    spot: Spot<'graph>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Edge {
    from: Vec<Named>,
    to: Vec<Named>,
}

#[derive(newtype_derive::Measure, Debug, Default)]
struct Crossings<'graph>(BTreeMap<Edge, Vec<Spot<'graph>>>);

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

impl<'graph> Use<'graph> {
    fn every(program: &'graph Program) -> impl Iterator<Item = Use<'graph>> {
        let graph = &program.graph;
        let signed = graph.stated(Relation::Names(Anchor::Known)).map(|row| {
            let spot = Spot { path: &graph.filing(row.file).path, line: row.line };
            Use { from: graph.item(row.subject), to: graph.item(row.object), spot }
        });
        let spoken = program.bodies.iter().flat_map(|speech| {
            speech.claims.iter().filter(|claim| matches!(claim.relation, Relation::Names(_))).map(|claim| {
                let spot = Spot { path: &speech.filing.path, line: claim.line };
                Use { from: &claim.subject, to: &claim.object, spot }
            })
        });
        signed.chain(spoken)
    }

    fn crossing(&self) -> Option<Edge> {
        let within = self.from.kind() == Kind::Module && self.from.kin(self.to) == Kin::Own;
        let rooted = within && self.from.steps().first() == self.to.steps().first();
        let edge = rooted.then(|| Edge { from: self.from.spelled(Grain::Rooted), to: self.to.inside() })?;
        Some(edge).filter(|crossing| crossing.from != crossing.to)
    }
}

impl ModuleCycles {
    pub(crate) fn judged(program: &Program, _: &[Arc<Package>]) -> Vec<Finding> {
        let used = Use::every(program).filter_map(|held| {
            let crossing = Crossings(BTreeMap::from([(held.crossing()?, vec![held.spot])]));
            Some(BTreeMap::from([(held.from.crated(Grain::Rooted), crossing)]))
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
            Text::from("::").separating(steps)
        };
        let closing = |edge: &Edge| cycle.contains(&&edge.from) && cycle.contains(&&edge.to);
        let first = self.0.iter().filter_map(|(edge, spots)| Some((edge, spots.first()?)));
        let inside = || first.clone().filter(|(edge, _spot)| closing(edge));
        let uses = inside().map(|(edge, spot)| Naming::Edge {
            from: shown(&edge.from),
            to: shown(&edge.to),
            path: spot.path,
            line: spot.line,
        });
        let listed = Text::from(", ");
        let cyclic = Cyclic::Modules {
            modules: listed.separating(cycle.iter().map(|module| shown(module))),
            uses: listed.separating(uses),
        };
        inside().next().map(|(_edge, spot)| spot.line.found(&cyclic).in_file(Rule::ModuleCycles, spot.path))
    }
}
