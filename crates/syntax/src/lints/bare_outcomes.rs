use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use variant_ports::{Enumerated, Meaning};

use crate::claims::{Grain, Item, Kind, Mark};
use crate::finding::Finding;
use crate::resolved::{Id, Resolved, Slot, Typed};
use crate::standard::Standard;
use crate::workspace::{Charter, Package};

#[derive(strum::EnumMessage, strum::IntoStaticStr, strum::VariantArray, Clone, Copy, Debug, PartialEq, Eq)]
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
        let erring = outcomes.filter_map(Typed::second);
        let named = erring.flat_map(|error| error.leaf.held.iter().copied());
        let judge = BareOutcomes {
            graph,
            own: packages.iter().map(|package| (&package.krate, package.charter())).collect(),
            failures: named.filter(|held| graph.item(*held).kinded(Kind::Type).is_some()).collect(),
        };
        slots().filter(|slot| judge.fixed(slot).is_none()).flat_map(|slot| judge.found(slot)).collect()
    }

    fn fixed(&self, slot: &Slot) -> Option<&Item> {
        let method = self.graph.item(slot.above).kinded(Kind::Term).map(|_method| slot.above)?;
        self.graph.worn(method).filter(|worn| self.foreign(worn).is_some())
    }

    fn foreign(&self, item: &Item) -> Option<Item> {
        Some(item.crated(Grain::Whole)).filter(|krate| !self.own.contains_key(krate))
    }

    fn constructing(&self, slot: &Slot) -> Option<Standard> {
        let krate = &self.graph.filing(slot.file).krate;
        self.own.get(krate).filter(|charter| **charter == Charter::Port)?;
        let made = slot.written.first().filter(|made| made.known(self.graph) == Some(Standard::From))?;
        made.within.first()?.known(self.graph)
    }

    fn found(&self, slot: &Slot) -> Vec<Finding> {
        let read = self.constructing(slot);
        let held = slot.types().flat_map(|typed| Shape::VARIANTS.iter().filter_map(|shape| shape.shown(self, typed)));
        let named = held.filter(|shape| *shape != Shape::Flag || read != Some(Standard::Flag));
        named.map(|shape| self.finding(slot, shape)).collect()
    }

    fn finding(&self, slot: &Slot, shape: Shape) -> Finding {
        let above = self.graph.item(slot.above).shown();
        let found = slot.line.found(format_args!("{above} holds {}", shape.meaning()), shape.into());
        found.in_file(BareOutcomes::HEADLINE, &self.graph.filing(slot.file).path)
    }
}

impl Shape {
    fn shown(self, judge: &BareOutcomes<'_>, typed: &Typed) -> Option<Shape> {
        let graph = judge.graph;
        let first = typed.within.first().and_then(|inner| inner.known(graph));
        let second = typed.second().and_then(|inner| inner.known(graph));
        let known = typed.known(graph);
        let found = match self {
            Shape::Flag => known == Some(Standard::Flag),
            Shape::Tuple => known == Some(Standard::Tuple),
            Shape::Emptied => match known {
                Some(Standard::Outcome | Standard::Performed | Standard::Threaded) => first == Some(Standard::Unit),
                held => held == Some(Standard::Formatted),
            },
            Shape::Told => known == Some(Standard::Outcome) && matches!(second, Some(Standard::Text | Standard::Str)),
            Shape::Witness => known == Some(Standard::Optional) && first == Some(Standard::Unit),
            Shape::Refusal => {
                let inner = typed.within.first().into_iter().flat_map(|inner| &inner.leaf.held);
                known == Some(Standard::Optional) && inner.into_iter().any(|held| judge.failures.contains(held))
            }
            Shape::Filled => known == Some(Standard::List) && typed.leaf.marks.contains(&Mark::Mutated),
            Shape::Converted => {
                let leaves = typed.types().skip(1).filter(|inner| inner.within.is_empty());
                let read = leaves.flat_map(|inner| &inner.leaf.held).map(|held| graph.item(*held));
                let standard = Item::standard();
                let mut held = read.filter(|item| item.kinded(Kind::Type).and(item.sibling(&standard)).is_some());
                matches!(known, Some(Standard::TryFrom | Standard::TryInto)) && held.next().is_some()
            }
        };
        found.then_some(self)
    }
}
