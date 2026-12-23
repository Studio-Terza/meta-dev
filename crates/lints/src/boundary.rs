use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use claims::{Item, Kind, Mark, Trim};
use graph::{Author, Id, Resolved, Slot};
use workspace::{Charter, Package};

#[derive(Debug)]
pub(crate) struct Boundary<'held> {
    graph: &'held Resolved,
    known: BTreeMap<&'held Item, Charter>,
    constructors: BTreeSet<Id>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Side {
    Foreign,
    Own,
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

impl<'held> Boundary<'held> {
    pub(crate) fn of(graph: &'held Resolved, packages: &'held [Arc<Package>]) -> Boundary<'held> {
        let wrapping = graph.owners().filter(|owned| Wrapping::of(graph, owned.owner) == Wrapping::Newtype);
        let constructing = wrapping.flat_map(|owned| {
            let declared = graph.item(owned.owner).node(Trim::Declared);
            let detached = owned.members.iter().map(|member| member.method);
            detached.filter(move |method| {
                let given = graph.given(*method);
                graph.receiver(*method) == Some(Mark::Detached)
                    && given
                        .is_some_and(|slot| slot.named().any(|held| graph.item(held).node(Trim::Declared) == declared))
            })
        });
        Boundary {
            graph,
            known: packages.iter().map(|package| (&package.krate, package.charter())).collect(),
            constructors: constructing.collect(),
        }
    }

    pub(crate) fn slotted(&self, slot: &Slot) -> Side {
        let krate = &self.graph.filing(slot.file).krate;
        match self.graph.item(slot.held).marks().last() {
            Some(Mark::Held) => match Wrapping::of(self.graph, slot.above) {
                Wrapping::Newtype => self.ported(krate),
                Wrapping::Several => Side::Own,
            },
            _signature => self.spoken(slot.above, krate),
        }
    }

    pub(crate) fn spoken(&self, above: Id, krate: &Item) -> Side {
        let item = self.graph.item(above);
        let free = item.kind() == Kind::Term
            && item.steps().iter().all(|step| matches!(Kind::from(step), Kind::Module | Kind::Term));
        let wrapped = item.kind() == Kind::Type && Wrapping::of(self.graph, above) == Wrapping::Newtype;
        let fixed = free || wrapped || self.graph.author(above) == Author::Theirs;
        if fixed || self.constructors.contains(&above) { self.ported(krate) } else { Side::Own }
    }

    fn ported(&self, krate: &Item) -> Side {
        match self.known.get(krate) {
            Some(Charter::Port) => Side::Foreign,
            Some(Charter::Plain) | None => Side::Own,
        }
    }
}
