use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use crate::claims::{Item, Kin, Kind, Mark};
use crate::finding::Finding;
use crate::resolved::{Author, Id, Resolved, Slot, Typed};
use crate::rule::Rule;
use crate::standard::Standard;
use crate::workspace::{Charter, Package};

#[derive(strum::Display, strum::EnumMessage, Clone, Copy, Debug)]
enum Holding<'graph> {
    #[strum(to_string = "{0} holds a bool", message = "an enum names both cases, and one port reads the bool into it")]
    Flag(&'graph str),
    #[strum(
        to_string = "{0} holds a Result of nothing",
        message = "a Result carries the value that passed, or a receipt of the effect"
    )]
    Emptied(&'graph str),
    #[strum(to_string = "{0} holds a Result with a string error", message = "errors are an enum with thiserror")]
    Told(&'graph str),
    #[strum(
        to_string = "{0} holds an Option of nothing, a bool in disguise",
        message = "carry the thing that was found"
    )]
    Witness(&'graph str),
    #[strum(
        to_string = "{0} holds an Option of a failure",
        message = "a Result carries the value that passed beside its error"
    )]
    Refusal(&'graph str),
    #[strum(to_string = "{0} holds a tuple", message = "values that travel together are a struct")]
    Tuple(&'graph str),
    #[strum(to_string = "{0} holds a &mut Vec any caller can push to", message = "give it a type that owns its rules")]
    Filled(&'graph str),
    #[strum(
        to_string = "{0} holds a conversion that can fail from a standard type",
        message = "parse the text once, through FromStr or a Grammar"
    )]
    Converted(&'graph str),
}

#[derive(Debug)]
pub(crate) struct BareOutcomes<'held> {
    graph: &'held Resolved,
    own: BTreeMap<&'held Item, Charter>,
    failures: BTreeSet<Id>,
}

impl BareOutcomes<'_> {
    pub(crate) fn judged(graph: &Resolved, packages: &[Arc<Package>]) -> Vec<Finding> {
        let slots = || graph.slots().iter();
        let outcomes = slots().flat_map(Slot::types).filter(|made| made.known(graph) == Some(Standard::Outcome));
        let erring = outcomes.filter_map(|made| made.within.get(1));
        let named = erring.flat_map(|error| error.leaf.held.iter().copied());
        let judge = BareOutcomes {
            graph,
            own: packages.iter().map(|package| (&package.krate, package.charter())).collect(),
            failures: named.filter(|held| graph.item(*held).kind() == Kind::Type).collect(),
        };
        slots().filter(|slot| graph.author(slot.above) == Author::Ours).flat_map(|slot| judge.found(slot)).collect()
    }

    fn constructing(&self, slot: &Slot) -> Option<Standard> {
        let krate = &self.graph.filing(slot.file).krate;
        self.own.get(krate).filter(|charter| **charter == Charter::Port)?;
        let made = slot.written.first().filter(|made| made.known(self.graph) == Some(Standard::From))?;
        made.within.first()?.known(self.graph)
    }

    fn found(&self, slot: &Slot) -> Vec<Finding> {
        let read = self.constructing(slot).filter(|constructed| *constructed == Standard::Flag);
        let typed = slot.types().filter(|typed| read.is_none() || typed.known(self.graph) != read);
        let held = typed.flat_map(|refused| self.holding(self.graph.item(slot.above).shown(), refused));
        held.map(|holding| slot.line.found(&holding).in_file(Rule::BareOutcomes, &self.graph.filing(slot.file).path))
            .collect()
    }

    fn holding<'graph>(&self, above: &'graph str, typed: &Typed) -> Vec<Holding<'graph>> {
        let inner = |at: usize| typed.within.get(at).and_then(|within| within.known(self.graph));
        let nothing = (inner(0) == Some(Standard::Unit)).then_some(above);
        let found = match typed.known(self.graph) {
            Some(Standard::Flag) => [Some(Holding::Flag(above)), None],
            Some(Standard::Tuple) => [Some(Holding::Tuple(above)), None],
            Some(Standard::Formatted) => [Some(Holding::Emptied(above)), None],
            Some(Standard::Performed | Standard::Threaded) => [nothing.map(Holding::Emptied), None],
            Some(Standard::Outcome) => {
                let told = matches!(inner(1), Some(Standard::Text | Standard::Str));
                [nothing.map(Holding::Emptied), told.then_some(Holding::Told(above))]
            }
            Some(Standard::Optional) => {
                let mut held = typed.within.first().into_iter().flat_map(|within| &within.leaf.held);
                let refused = held.any(|item| self.failures.contains(item)).then_some(Holding::Refusal(above));
                [nothing.map(Holding::Witness), refused]
            }
            Some(Standard::List) => [typed.leaf.marks.contains(&Mark::Mutated).then_some(Holding::Filled(above)), None],
            Some(Standard::TryFrom | Standard::TryInto) => {
                let leaves = typed.types().skip(1).filter(|within| within.within.is_empty());
                let mut read = leaves.flat_map(|within| &within.leaf.held).map(|held| self.graph.item(*held));
                let standard = Item::standard();
                let foreign = read.any(|item| item.kind() == Kind::Type && item.kin(&standard) == Kin::Own);
                [foreign.then_some(Holding::Converted(above)), None]
            }
            Some(_) | None => [None, None],
        };
        found.into_iter().flatten().collect()
    }
}
