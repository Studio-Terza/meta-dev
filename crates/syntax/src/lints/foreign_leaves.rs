use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use file_ports::Text;
use graph::{Author, Id, Item, Kind, Mark, Program, Resolved, Slot};
use workspace::{Charter, Package};

use crate::finding::Finding;
use crate::rule::Rule;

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Wrapping {
    Newtype,
    Several,
}

impl Wrapping {
    fn of(graph: &Resolved, owner: Id) -> Wrapping {
        match graph.fields(owner).collect::<Vec<&Slot>>().as_slice() {
            [_alone] => Wrapping::Newtype,
            [] | [_, ..] => Wrapping::Several,
        }
    }
}

impl<'held> ForeignLeaves<'held> {
    pub(crate) fn judged(program: &'held Program, packages: &'held [Arc<Package>]) -> Vec<Finding> {
        let graph = &program.graph;
        let wrapping = graph.owners().filter(|owned| Wrapping::of(graph, owned.owner) == Wrapping::Newtype);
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
        let typed = leaves.filter(|held| self.graph.item(**held).kind() == Kind::Type);
        let leaked = typed.filter(|held| self.graph.author(**held) == Author::Theirs).map(|held| Leaked::Leaf {
            above: Text::from(self.graph.item(slot.above)),
            leaf: Text::from(self.graph.item(*held)),
        });
        let path = &self.graph.filing(slot.file).path;
        leaked.map(|leaf| Rule::ForeignLeaves.found(path, slot.line, &leaf)).collect()
    }

    fn placed(&self, slot: &Slot) -> Side {
        let charter = self.known.get(&self.graph.filing(slot.file).krate).copied().unwrap_or(Charter::Plain);
        let above = self.graph.item(slot.above);
        let bordering = || match self.graph.item(slot.held).marks().last() {
            Some(Mark::Held) => Wrapping::of(self.graph, slot.above) == Wrapping::Newtype,
            _signature => {
                above.steps().iter().all(|step| matches!(Kind::from(step), Kind::Module | Kind::Term))
                    || self.graph.author(slot.above) == Author::Theirs
                    || self.constructors.contains(&slot.above)
            }
        };
        if charter == Charter::Port && bordering() { Side::Boundary } else { Side::Core }
    }
}
