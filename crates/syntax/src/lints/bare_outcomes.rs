use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use variant_ports::Meaning;

use crate::claims::{Item, Kin, Kind, Mark};
use crate::finding::Finding;
use crate::resolved::{Author, Id, Resolved, Slot, Typed};
use crate::standard::Standard;
use crate::workspace::{Charter, Package};

#[derive(strum::EnumMessage, strum::IntoStaticStr, Clone, Copy, Debug, PartialEq, Eq)]
enum Shape {
    #[strum(message = "a bool", serialize = "an enum names both cases, and one port reads the bool into it")]
    Flag,
    #[strum(
        message = "a Result of nothing",
        serialize = "a Result carries the value that passed, or a receipt of the effect"
    )]
    Emptied,
    #[strum(message = "a Result with a string error", serialize = "errors are an enum with thiserror")]
    Told,
    #[strum(message = "an Option of nothing, a bool in disguise", serialize = "carry the thing that was found")]
    Witness,
    #[strum(message = "an Option of a failure", serialize = "a Result carries the value that passed beside its error")]
    Refusal,
    #[strum(message = "a tuple", serialize = "values that travel together are a struct")]
    Tuple,
    #[strum(message = "a &mut Vec any caller can push to", serialize = "give it a type that owns its rules")]
    Filled,
    #[strum(
        message = "a conversion that can fail from a standard type",
        serialize = "parse the text once, through FromStr or a Grammar"
    )]
    Converted,
}

#[derive(Debug)]
pub(crate) struct BareOutcomes<'held> {
    graph: &'held Resolved,
    own: BTreeMap<&'held Item, Charter>,
    failures: BTreeSet<Id>,
}

impl BareOutcomes<'_> {
    pub(crate) const HEADLINE: &'static str = "a type in an affordance says what was found or made: no bool, no Result<(), E> or string error, no Option<()> or Option of a failure, no tuple, no &mut Vec, no TryFrom a standard type";
    pub(crate) const WITNESS: &'static str =
        "carry the thing that was found: the matched node, the value that passed, or an enum naming the case";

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
        let read = self.constructing(slot);
        let held = slot.types().flat_map(|typed| self.shapes(typed));
        let named = held.filter(|shape| *shape != Shape::Flag || read != Some(Standard::Flag));
        named.map(|shape| self.finding(slot, shape)).collect()
    }

    fn shapes(&self, typed: &Typed) -> Vec<Shape> {
        let inner = |at: usize| typed.within.get(at).and_then(|within| within.known(self.graph));
        let emptied = (inner(0) == Some(Standard::Unit)).then_some(Shape::Emptied);
        let found = match typed.known(self.graph) {
            Some(Standard::Flag) => [Some(Shape::Flag), None],
            Some(Standard::Tuple) => [Some(Shape::Tuple), None],
            Some(Standard::Formatted) => [Some(Shape::Emptied), None],
            Some(Standard::Performed | Standard::Threaded) => [emptied, None],
            Some(Standard::Outcome) => {
                [emptied, matches!(inner(1), Some(Standard::Text | Standard::Str)).then_some(Shape::Told)]
            }
            Some(Standard::Optional) => {
                let mut held = typed.within.first().into_iter().flat_map(|within| &within.leaf.held);
                let refused = held.any(|item| self.failures.contains(item)).then_some(Shape::Refusal);
                [emptied.map(|_nothing| Shape::Witness), refused]
            }
            Some(Standard::List) => [typed.leaf.marks.contains(&Mark::Mutated).then_some(Shape::Filled), None],
            Some(Standard::TryFrom | Standard::TryInto) => {
                let leaves = typed.types().skip(1).filter(|within| within.within.is_empty());
                let mut read = leaves.flat_map(|within| &within.leaf.held).map(|held| self.graph.item(*held));
                let standard = Item::standard();
                let foreign = read.any(|item| item.kind() == Kind::Type && item.kin(&standard) == Kin::Own);
                [foreign.then_some(Shape::Converted), None]
            }
            Some(_) | None => [None, None],
        };
        found.into_iter().flatten().collect()
    }

    fn finding(&self, slot: &Slot, shape: Shape) -> Finding {
        let above = self.graph.item(slot.above).shown();
        let found = slot.line.found(format_args!("{above} holds {}", shape.meaning()), shape.into());
        found.in_file(BareOutcomes::HEADLINE, &self.graph.filing(slot.file).path)
    }
}
