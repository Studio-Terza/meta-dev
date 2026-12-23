use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use file_ports::Text;
use pipeline::{Edges, Measure};
use rayon::prelude::*;

use crate::claims::{Anchor, Item, Kin, Kind, Mark, Node, Relation, Trim};
use crate::finding::Finding;
use crate::heard::{Filing, Place};
use crate::program::Program;
use crate::resolved::{Id, Resolved, Row, Slot};
use crate::rule::Rule;
use crate::workspace::Package;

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
        let deeper = every.iter().filter(|export| export.item.kind() == Kind::Module);
        let modules = Edges::total(deeper.map(|export| Edges::edge(export.module, export.item)));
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
        let hidden = move |slot: &&Slot| {
            let within = graph.item(slot.held).mark() == Some(Mark::Held);
            let above = graph.item(slot.above);
            let acting = above.kind() == Kind::Term && above.node(Trim::Declared).kind() != Kind::Term;
            (within && !shown.contains(&slot.held)) || (acting && !shown.contains(&slot.above))
        };
        let declares = graph.stated(Relation::Declares).map(|row| graph.item(row.object));
        let every = declares.filter(|item| matches!(item.kind(), Kind::Type | Kind::Trait | Kind::Term));
        let local: BTreeSet<Node<'held>> = every.map(|item| item.node(Trim::Unmarked)).collect();
        let node = |end: Id| graph.item(end).node(Trim::Declared);
        let faced = graph.slots().iter().filter(move |slot| !hidden(slot)).flat_map(move |slot| {
            let owner = node(slot.above);
            let worn = || graph.worn(slot.above).map(|colour| colour.node(Trim::Declared));
            let housed = owner.kin(graph.filing(slot.file).krate.node(Trim::Unmarked)) == Kin::Own;
            let facing = if housed && local.contains(&owner) { Some(owner) } else { worn() };
            let beside = slot.named().filter_map(|held| Some((facing?, node(held))));
            beside.filter(|(face, reached)| face.kin(*reached) == Kin::Own).collect::<Vec<_>>()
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
        let speaking = program.bodies.par_iter().map(|speech| {
            let using = speech.claims.iter().map(|claim| {
                Users::using(exports, &claim.subject, &claim.object, User::of(&speech.filing, &claim.subject))
            });
            Users::total(using)
        });
        Users::total(signed.chain(speaking.collect::<Vec<Users<'held>>>()))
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
        let libraries = graph.read().filter(|filing| filing.compiled.is_some());
        let roots = libraries.filter(|filing| filing.module.own == filing.module.root);
        roots.flat_map(|filing| surface.unused(filing)).collect()
    }

    fn unused(&self, filing: &'held Filing) -> Vec<Finding> {
        let krate = &filing.krate;
        let exported = self.exports.below(filing.module.root.node(Trim::Unmarked));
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
            export.row.line.found(&Unused::Export(named)).in_file(Rule::PublicSurface, path)
        });
        found.collect()
    }
}
