use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use claims::{Anchor, Filing, Item, Kin, Kind, Mark, Node, Place, Relation, Trim};
use file_ports::Text;
use graph::{Id, Program, Resolved, Row, Slot};
use pipeline::{Edges, Measure};
use thread_ports::Spread;
use workspace::Package;

use crate::finding::Finding;
use crate::rule::Rule;

#[derive(Debug)]
pub(crate) struct PublicSurface<'held> {
    graph: &'held Resolved,
    exports: Exports<'held>,
    users: Users<'held>,
    faces: Faces<'held>,
}

#[derive(Debug)]
struct Faces<'held>(Edges<Node<'held>, Node<'held>>);

#[derive(Clone, Copy, Debug)]
struct Export<'held> {
    module: Node<'held>,
    above: &'held Item,
    item: Node<'held>,
    row: &'held Row,
}

#[derive(Debug)]
struct Exports<'held> {
    graph: &'held Resolved,
    within: BTreeMap<Node<'held>, Vec<Export<'held>>>,
    modules: Edges<Node<'held>, Node<'held>>,
    items: BTreeSet<Node<'held>>,
}

#[derive(newtype_derive::Measure, Debug, Default)]
struct Users<'held>(BTreeMap<Node<'held>, BTreeSet<User<'held>>>);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Built {
    Library,
    Binary,
    Tests,
    Quoted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct User<'held> {
    krate: &'held Item,
    built: Built,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Reader {
    Beside,
    Tests,
    Shipped,
}

#[derive(strum::Display, strum::EnumMessage, Clone, Debug)]
enum Unused {
    #[strum(to_string = "{0} is exported but no other crate names it", message = "export it when a user appears")]
    Export(Text),
}

impl<'held> User<'held> {
    fn of(filing: &'held Filing, subject: &Item) -> User<'held> {
        let built = match (filing.place, &filing.compiled, subject.mark()) {
            (Place::Tests, _, _) => Built::Tests,
            (Place::Shipped, _, Some(Mark::Quoted)) => Built::Quoted,
            (Place::Shipped, Some(_library), _) => Built::Library,
            (Place::Shipped, None, _) => Built::Binary,
        };
        User { krate: &filing.krate, built }
    }

    fn reading(self, exporter: &Item) -> Option<Reader> {
        match (self.krate.kin(exporter), self.built) {
            (Kin::Own, Built::Library | Built::Quoted) => None,
            (Kin::Own, Built::Tests) | (Kin::Foreign, Built::Quoted) => Some(Reader::Beside),
            (Kin::Foreign, Built::Tests) => Some(Reader::Tests),
            (Kin::Own | Kin::Foreign, Built::Binary) | (Kin::Foreign, Built::Library) => Some(Reader::Shipped),
        }
    }
}

impl<'held> Exports<'held> {
    fn of(graph: &'held Resolved) -> Exports<'held> {
        let exporting = graph.stated(Relation::Exports).chain(graph.stated(Relation::Names(Anchor::Known)));
        let shown = exporting.filter_map(|row| {
            let above = graph.item(row.subject);
            let shows = match row.relation {
                Relation::Exports => above.kind() == Kind::Module,
                _named => above.mark() == Some(Mark::Exported),
            };
            let item = graph.item(row.object).node(Trim::Declared);
            shows.then(|| Export { module: above.node(Trim::Unmarked), above, item, row })
        });
        let every: Vec<Export<'held>> = shown.collect();
        let modules = Edges::total(every.iter().map(|export| Edges::edge(export.module, export.item)));
        let named = every.iter().filter(|export| !export.above.marks().contains(&Mark::UsedWhole));
        let within = Measure::total(named.map(|export| BTreeMap::from([(export.module, vec![*export])])));
        Exports { graph, within, modules, items: every.iter().map(|export| export.item).collect() }
    }

    fn below(&self, module: Node<'held>) -> Vec<Export<'held>> {
        let reached = self.modules.reachable([&module]);
        reached.into_iter().flat_map(|within| self.within.get(within).into_iter().flatten()).copied().collect()
    }
}

impl<'held> Faces<'held> {
    fn of(exports: &Exports<'held>) -> Faces<'held> {
        let graph = exports.graph;
        let shown: BTreeSet<Id> = graph.stated(Relation::Exports).map(|row| row.object).collect();
        let visible = move |slot: &&Slot| {
            let hiding = match (graph.item(slot.held).mark(), graph.item(slot.above).kind()) {
                (Some(Mark::Held), _) => Some(slot.held),
                (_, Kind::Term) => Some(slot.above),
                _worn => None,
            };
            hiding.is_none_or(|item| shown.contains(&item))
        };
        let declares = graph.stated(Relation::Declares).map(|row| graph.item(row.object));
        let every = declares.filter(|item| matches!(item.kind(), Kind::Type | Kind::Trait | Kind::Term));
        let local: BTreeSet<Node<'held>> = every.map(|item| item.node(Trim::Unmarked)).collect();
        let node = |end: Id| graph.item(end).node(Trim::Declared);
        let faced = graph.slots().iter().filter(visible).flat_map(move |slot| {
            let owner = node(slot.above);
            let krate = graph.filing(slot.file).krate.node(Trim::Unmarked);
            let facing = match (owner.kin(krate), local.get(&owner)) {
                (Kin::Own, Some(own)) => Some(*own),
                (Kin::Own, None) | (Kin::Foreign, _) => {
                    graph.worn(slot.above).map(|colour| colour.node(Trim::Declared))
                }
            };
            slot.named().filter_map(|held| Some((facing?, node(held)))).collect::<Vec<_>>()
        });
        let once: BTreeSet<(Node<'held>, Node<'held>)> = faced.collect();
        let homes = exports.within.values().flatten().map(|export| (export.item, export.module));
        Faces(Edges::total(once.into_iter().chain(homes).map(|(face, reached)| Edges::edge(face, reached))))
    }
}

impl<'held> Users<'held> {
    fn of(program: &'held Program, exports: &Exports<'held>) -> Users<'held> {
        let graph = &program.graph;
        let relations = [Relation::Names, Relation::Binds, Relation::Implements].map(|named| named(Anchor::Known));
        let signed = relations.into_iter().flat_map(|relation| graph.stated(relation)).map(|row| {
            let subject = graph.item(row.subject);
            Users::using(exports, subject, graph.item(row.object), User::of(graph.filing(row.file), subject))
        });
        let speaking = program.bodies.as_slice().spread(|speech| {
            let using = speech.claims.iter().map(|claim| {
                Users::using(exports, &claim.subject, &claim.object, User::of(&speech.filing, &claim.subject))
            });
            Users::total(using)
        });
        Users::total(signed.chain(speaking))
    }

    fn using(exports: &Exports<'held>, subject: &Item, object: &'held Item, user: User<'held>) -> Users<'held> {
        let whole = (subject.mark() == Some(Mark::UsedWhole)).then(|| object.node(Trim::Unmarked));
        let globbed = whole.map_or_default(|glob| exports.below(glob)).into_iter().map(|export| export.item);
        let named = Some(object.node(Trim::Declared)).filter(|item| exports.items.contains(item));
        Users(globbed.chain(named).map(|item| (item, BTreeSet::from([user]))).collect())
    }
}

impl<'held> PublicSurface<'held> {
    pub(crate) fn judged(program: &'held Program, _: &[Arc<Package>]) -> Vec<Finding> {
        let graph = &program.graph;
        let exports = Exports::of(graph);
        let users = Users::of(program, &exports);
        let faces = Faces::of(&exports);
        let surface = PublicSurface { graph, exports, users, faces };
        let compiled = graph.read().filter_map(|filing| Some((filing.compiled.as_ref()?, &filing.module.root)));
        let libraries: BTreeSet<(&Item, &Item)> = compiled.collect();
        libraries.into_iter().flat_map(|(krate, root)| surface.unused(krate, root)).collect()
    }

    fn unused(&self, krate: &Item, root: &'held Item) -> Vec<Finding> {
        let exported = self.exports.below(root.node(Trim::Unmarked));
        let users = exported.iter().flat_map(|export| {
            let named = self.users.0.get(&export.item).into_iter().flatten();
            named.filter_map(|user| Some((&export.item, user.reading(krate)?)))
        });
        let read: Vec<(&Node<'held>, Reader)> = users.collect();
        let class = read.iter().map(|(_item, reader)| *reader).max();
        let counted = read.iter().filter(|(_item, reader)| *reader == Reader::Beside || Some(*reader) == class);
        let live = self.faces.0.reachable(counted.map(|(item, _reader)| *item));
        let dead = exported.iter().filter(|export| !live.contains(&export.item));
        let found = dead.map(|export| {
            let path = &self.graph.filing(export.row.file).path;
            let named = Text::from(self.graph.item(export.row.object));
            Rule::PublicSurface.found(path, export.row.line, &Unused::Export(named))
        });
        found.collect()
    }
}
