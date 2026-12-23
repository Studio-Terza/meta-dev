use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use claims::{Item, Kin, Kind, Named, Place, Relation};
use file_ports::{Joint, Text};
use graph::Program;
use number_ports::Count;
use pipeline::{Edges, Measure};
use workspace::Package;

use crate::finding::Finding;
use crate::rule::Rule;
use crate::used::{Overlap, Use};

#[derive(Debug)]
pub(crate) struct CrateSplits;

#[derive(strum::Display, strum::EnumMessage, Clone, Debug)]
enum Split {
    #[strum(
        to_string = "{over} types stand over the boundary, in {modules}, and {held} in it",
        message = "move the types that only build on the boundary into a crate of their own"
    )]
    Over { over: Count, held: Count, modules: Text },
}

impl CrateSplits {
    pub(crate) fn judged(program: &Program, packages: &[Arc<Package>]) -> Vec<Finding> {
        let used: Vec<Use<'_>> = Use::every(program).filter(|held| held.filing.place == Place::Shipped).collect();
        let claiming = packages.iter().filter_map(|package| Some((package, package.claims.first()?)));
        let split = claiming.filter_map(|(package, claim)| {
            Some(Rule::CrateSplits.found(&package.manifest, claim.line, &Split::of(program, package, &used)?))
        });
        split.collect()
    }
}

impl Split {
    fn of(program: &Program, package: &Package, used: &[Use<'_>]) -> Option<Split> {
        let graph = &program.graph;
        let own = |item: &Item| item.kin(&package.krate) == Kin::Own;
        let inside = || used.iter().filter(|held| own(held.subject));
        let meeting = |held: &&Use<'_>| package.claims.iter().any(|claim| held.meeting(claim) == Overlap::Shared);
        let touching: BTreeSet<Vec<Named>> = inside().filter(meeting).map(|held| held.subject.inside()).collect();
        let crossings = inside().filter_map(|held| held.crossing());
        let edges: Edges<Vec<Named>, Vec<Named>> =
            Measure::total(crossings.map(|crossing| Edges::edge(crossing.from, crossing.to)));
        let shipped = graph.stated(Relation::Declares).filter(|row| graph.filing(row.file).place == Place::Shipped);
        let declared = shipped.map(|row| graph.item(row.object)).filter(|item| own(item));
        let types: BTreeMap<Vec<Named>, Count> =
            Count::grouped(declared.filter(|item| matches!(item.kind(), Kind::Type | Kind::Trait)).map(Item::inside));
        let below = edges.reachable(&touching);
        let stray = types.iter().filter(|(module, _count)| {
            let reaching = edges.reachable([*module]).into_iter().any(|reached| touching.contains(reached));
            reaching && !touching.contains(*module) && !below.contains(*module)
        });
        let (modules, standing): (Vec<&Vec<Named>>, Vec<Count>) = stray.unzip();
        let within = types.iter().filter(|(module, _count)| touching.contains(*module));
        let [over, held] = [Count::total(standing), Count::total(within.map(|(_module, count)| *count))];
        (over > held).then(|| Split::Over {
            over,
            held,
            modules: Joint::Listed.joining(modules.iter().map(|module| Joint::Path.joining(*module))),
        })
    }
}
