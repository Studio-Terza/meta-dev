use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use claims::{Item, Kin, Kind, Mark, Standard};
use file_ports::Text;
use graph::{Author, Id, Program, Resolved, Slot, Typed};
use workspace::{Charter, Package};

use crate::finding::Finding;
use crate::rule::Rule;

#[derive(strum::Display, strum::EnumMessage, Clone, Debug)]
enum Holding {
    #[strum(to_string = "{0} holds a bool", message = "an enum names both cases, and one port reads the bool into it")]
    Flag(Text),
    #[strum(
        to_string = "{0} holds a Result of nothing",
        message = "a Result carries the value that passed, or a receipt of the effect"
    )]
    Emptied(Text),
    #[strum(to_string = "{0} holds a Result with a string error", message = "errors are an enum with thiserror")]
    Told(Text),
    #[strum(
        to_string = "{0} holds an Option of nothing, a bool in disguise",
        message = "carry the thing that was found"
    )]
    Witness(Text),
    #[strum(
        to_string = "{0} holds an Option of a failure",
        message = "a Result carries the value that passed beside its error"
    )]
    Refusal(Text),
    #[strum(to_string = "{0} holds a tuple", message = "values that travel together are a struct")]
    Tuple(Text),
    #[strum(to_string = "{0} holds a &mut Vec any caller can push to", message = "give it a type that owns its rules")]
    Filled(Text),
    #[strum(
        to_string = "{0} holds a conversion that can fail from a standard type",
        message = "parse the text once, through FromStr or a Grammar"
    )]
    Converted(Text),
}

#[derive(Debug)]
pub(crate) struct BareOutcomes<'held> {
    graph: &'held Resolved,
    own: BTreeMap<&'held Item, Charter>,
    failures: BTreeSet<Id>,
}

impl BareOutcomes<'_> {
    pub(crate) fn judged(program: &Program, packages: &[Arc<Package>]) -> Vec<Finding> {
        let graph = &program.graph;
        let slots = || graph.slots().iter();
        let outcomes = slots().flat_map(Slot::types).filter(|made| made.known(graph) == Some(Standard::Outcome));
        let erring = outcomes.filter_map(|made| match made.within.as_slice() {
            [_passed, error, ..] => Some(error),
            [] | [_] => None,
        });
        let named = erring.flat_map(|error| error.leaf.held.iter().copied());
        let judge = BareOutcomes {
            graph,
            own: packages.iter().map(|package| (&package.krate, package.charter())).collect(),
            failures: named.filter(|held| graph.item(*held).kind() == Kind::Type).collect(),
        };
        let ours = slots().filter(|slot| match graph.item(slot.held).marks().last() {
            Some(Mark::Coloured) => graph.item(slot.above).kind() != Kind::Term,
            _signature => graph.author(slot.above) == Author::Ours,
        });
        ours.flat_map(|slot| judge.found(slot)).collect()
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
        let held = typed.flat_map(|refused| self.holding(self.graph.item(slot.above), refused));
        let path = &self.graph.filing(slot.file).path;
        held.map(|holding| Rule::BareOutcomes.found(path, slot.line, &holding)).collect()
    }

    fn holding(&self, above: &Item, typed: &Typed) -> Vec<Holding> {
        let named = || Text::from(above);
        let mut inner = typed.within.iter().map(|within| within.known(self.graph));
        let nothing = (inner.next() == Some(Some(Standard::Unit))).then(named);
        let found = match typed.known(self.graph) {
            Some(Standard::Flag) => [Some(Holding::Flag(named())), None],
            Some(Standard::Tuple) => [Some(Holding::Tuple(named())), None],
            Some(Standard::Formatted) => [Some(Holding::Emptied(named())), None],
            Some(Standard::Performed | Standard::Threaded) => [nothing.map(Holding::Emptied), None],
            Some(Standard::Outcome) => {
                let told = matches!(inner.next().flatten(), Some(Standard::Text | Standard::Str));
                [nothing.map(Holding::Emptied), told.then(|| Holding::Told(named()))]
            }
            Some(Standard::Optional) => {
                let mut held = typed.within.first().into_iter().flat_map(|within| &within.leaf.held);
                let refused = held.any(|item| self.failures.contains(item)).then(|| Holding::Refusal(named()));
                [nothing.map(Holding::Witness), refused]
            }
            Some(Standard::List) => [typed.leaf.marks.contains(&Mark::Mutated).then(|| Holding::Filled(named())), None],
            Some(Standard::TryFrom | Standard::TryInto) => {
                let leaves = typed.types().filter(|within| within.within.is_empty());
                let mut read = leaves.flat_map(|within| &within.leaf.held).map(|held| self.graph.item(*held));
                let standard = Item::standard();
                let foreign = read.any(|item| item.kind() == Kind::Type && item.kin(&standard) == Kin::Own);
                [foreign.then(|| Holding::Converted(named())), None]
            }
            Some(_) | None => [None, None],
        };
        found.into_iter().flatten().collect()
    }
}
