use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use file_ports::Text;

use crate::claims::{Grain, Item, Kind, Mark};
use crate::finding::Finding;
use crate::program::Program;
use crate::resolved::{Author, Id, Resolved, Slot};
use crate::rule::Rule;
use crate::standard::Standard;
use crate::workspace::{Charter, Package};

#[derive(Debug)]
pub(crate) struct ForeignLeaves<'held> {
    graph: &'held Resolved,
    known: BTreeMap<&'held Item, Charter>,
    constructors: BTreeSet<Id>,
}

#[derive(strum::Display, strum::EnumMessage, Clone, Debug)]
enum Leaked {
    #[strum(
        to_string = "{above} names {leaf}, a type we do not own",
        message = "take or give one of our own types; a port wraps the foreign one in the single field of a newtype, and only the newtype's constructor and the foreign interface's own signatures name it"
    )]
    Leaf { above: Text, leaf: Text },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Boundary,
    Core,
}

impl<'held> ForeignLeaves<'held> {
    pub(crate) fn judged(program: &'held Program, packages: &'held [Arc<Package>]) -> Vec<Finding> {
        let graph = &program.graph;
        let wrapping = graph.owners().filter(|owned| graph.fields(owned.owner).count() == 1);
        let constructing = wrapping.flat_map(|owned| {
            let detached = owned.members.iter().map(|member| member.method);
            detached.filter(move |method| {
                let given = graph.given(*method);
                graph.receiver(*method) == Some(Mark::Detached)
                    && given.is_some_and(|slot| slot.named().any(|held| held == owned.owner))
            })
        });
        let judge = ForeignLeaves {
            graph,
            known: packages.iter().map(|package| (&package.krate, package.charter())).collect(),
            constructors: constructing.collect(),
        };
        let core = graph.slots().iter().filter(|slot| judge.placed(slot) == Side::Core);
        core.flat_map(|slot| judge.found(slot)).collect()
    }

    fn found(&self, slot: &Slot) -> Vec<Finding> {
        let leaves = slot.types().filter(|typed| typed.within.is_empty()).flat_map(|typed| &typed.leaf.held);
        let leaked = leaves.filter(|held| self.origin(**held) == Author::Theirs).map(|held| Leaked::Leaf {
            above: Text::from(self.graph.item(slot.above)),
            leaf: Text::from(self.graph.item(*held)),
        });
        let path = &self.graph.filing(slot.file).path;
        leaked.map(|leaf| slot.line.found(&leaf).in_file(Rule::ForeignLeaves, path)).collect()
    }

    fn origin(&self, held: Id) -> Author {
        let item = self.graph.item(held);
        let shapes = matches!(self.graph.standard(held), Some(Standard::Unit | Standard::Never));
        let projected = item.steps().iter().any(|step| Kind::from(step) == Kind::Local);
        let owned = self.known.contains_key(&item.crated(Grain::Whole));
        if item.kind() != Kind::Type || shapes || projected || owned { Author::Ours } else { Author::Theirs }
    }

    fn placed(&self, slot: &Slot) -> Side {
        let charter = self.known.get(&self.graph.filing(slot.file).krate).copied().unwrap_or(Charter::Plain);
        let above = self.graph.item(slot.above);
        let place = self.graph.item(slot.held).marks().last().copied();
        let free = above.steps().iter().all(|step| matches!(Kind::from(step), Kind::Module | Kind::Term));
        let bordering = match (charter, place) {
            (Charter::Plain, _) => false,
            (Charter::Port, Some(Mark::Held)) => self.graph.fields(slot.above).count() == 1,
            (Charter::Port, _signature) => {
                free || self.graph.author(slot.above) == Author::Theirs || self.constructors.contains(&slot.above)
            }
        };
        if bordering { Side::Boundary } else { Side::Core }
    }
}
