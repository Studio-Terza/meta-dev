use std::collections::{BTreeMap, BTreeSet};
use std::iter;
use std::sync::Arc;

use file_ports::Location;

use pipeline::{Edges, Gathered, Measure};

use crate::claims::{Anchor, Claim, Claims, Grain, Item as Named, Kind, Place, Relation, Step};
use crate::finding::{Finding, Line};
use crate::hooks::{Descent, Expanded, Hooks, Node, Nodes};
use crate::known::Known;
use crate::lint::{Graph, Lint};
use crate::model::{
    Block, Enum, Field, File, Function, Held, Impl, Item, Items, Macro, Module, Name, Reach, Struct, Trait, Visibility,
};
use crate::named::Named as Spelled;
use crate::resolved::Resolved;
use crate::source::Source;
use crate::workspace::Package;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Reader {
    Neither,
    Own,
    Quoted,
    Tests,
    Shipped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Vantage {
    Foreign,
    Owned,
}

#[derive(Debug)]
pub(crate) struct PublicSurface<'file> {
    source: &'file Source,
    reader: Reader,
    own_crate: Option<Named>,
    claims: Gathered<Claim>,
    holders: Vec<Holder>,
    sights: Vec<Sight>,
}

#[derive(Debug)]
struct Holder {
    name: Option<Spelled>,
    members: Members,
}

#[derive(Clone, Copy, Debug)]
enum Members {
    Every,
    Marked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sight {
    Shown,
    Hidden,
}

impl Members {
    fn sight(self, visibility: Visibility) -> Sight {
        match (self, visibility) {
            (Members::Every, _) | (Members::Marked, Visibility::Public(_)) => Sight::Shown,
            (Members::Marked, Visibility::Restricted(_) | Visibility::Private) => Sight::Hidden,
        }
    }
}

impl Reader {
    fn read(self, vantage: Vantage) -> Reader {
        match (self, vantage) {
            (Reader::Own, Vantage::Foreign) => Reader::Neither,
            (Reader::Tests, Vantage::Owned) => Reader::Own,
            (Reader::Neither | Reader::Own | Reader::Quoted | Reader::Tests | Reader::Shipped, _) => self,
        }
    }

    fn counts(self, class: Reader) -> Option<Reader> {
        let whole = matches!(self, Reader::Own | Reader::Quoted);
        let read = class != Reader::Neither && (self == class || whole);
        read.then_some(self)
    }

    fn of(place: Place, reached: &Named) -> Reader {
        match (Reader::from(place), reached.kind()) {
            (Reader::Shipped, Kind::Macro) => Reader::Quoted,
            (reader, _named) => reader,
        }
    }
}

impl PublicSurface<'_> {
    fn sighting(&self, krate: &Spelled, reached: Step, line: Line) -> Option<Claim> {
        let foreign = Some(Named::krate(krate.read())).filter(|named| Some(named) != self.own_crate.as_ref())?;
        Some(self.source.states(Relation::Mentions, foreign.stepping([reached]), line))
    }

    fn exports(&mut self, krate: &Named, items: Items<'_>) {
        let levels = iter::successors(Some(vec![items]), |level| {
            let deeper: Vec<Items<'_>> = level
                .iter()
                .flat_map(|scope| scope.iter())
                .filter_map(|item| item.module().filter(|module| module.visibility().reach() == Reach::Exported))
                .filter_map(Module::items)
                .collect();
            match deeper.as_slice() {
                [] => None,
                [_, ..] => Some(deeper),
            }
        });
        let exported: Vec<Claim> = levels
            .flatten()
            .flat_map(|scope| scope.iter().flat_map(|item| PublicSurface::names(krate, item)))
            .collect();
        self.claims.gathering(exported);
    }

    fn names(krate: &Named, item: Item<'_>) -> Vec<Claim> {
        let export = |name: Spelled, line: Line| {
            Claim::new(krate.clone(), Relation::Exports, krate.below(Kind::Term, &[name]), line)
        };
        let head = item.head().filter(|head| head.visibility.reach() == Reach::Exported);
        let imported = head.and(item.import()).map(|used| {
            let bound = used.leaves().into_iter().filter_map(|leaf| leaf.end.bound);
            bound.map(|name| export(name.text(), name.line())).collect()
        });
        let derived = head.and_then(|exported| exported.attributes.derives(Known::ProcMacroDerive).into_iter().next());
        let named = derived
            .map(|word| export(word.text(), word.line()))
            .or_else(|| head.and_then(|exported| exported.name).map(|name| export(name.text(), name.line())));
        imported.unwrap_or_else(|| named.into_iter().collect())
    }

    fn holding(&mut self, name: Option<Spelled>, members: Members) -> Descent {
        self.holders.joining(vec![Holder { name, members }]);
        Descent::Into
    }

    fn seeing(&mut self, visibility: Visibility) -> Descent {
        let members = self.holders.last().map_or(Members::Marked, |holder| holder.members);
        self.sighted(members.sight(visibility))
    }

    fn sighted(&mut self, sight: Sight) -> Descent {
        self.sights.joining(vec![sight]);
        Descent::Into
    }

    fn holder(&self) -> Option<Spelled> {
        let shown = self.sights.iter().all(|sight| *sight == Sight::Shown);
        self.holders.last().and_then(|holder| holder.name.clone()).filter(|_| shown)
    }
}

impl Hooks for PublicSurface<'_> {
    const READS: Nodes = Nodes::of(&[
        Node::File,
        Node::Path,
        Node::Impl,
        Node::Struct,
        Node::Enum,
        Node::Trait,
        Node::Function,
        Node::Field,
        Node::Block,
        Node::Macro,
    ]);

    fn file(&mut self, file: File<'_>) -> Descent {
        let exporting = self.source.opened().standing().reach.exported().and(self.own_crate.clone());
        exporting.map_or_default(|krate| self.exports(&krate, file.items()));
        Descent::from(Some(self.reader).filter(|reader| *reader != Reader::Neither))
    }

    fn path(&mut self, path: crate::model::Path<'_>) -> Descent {
        let first = path.names().next().map(Name::text);
        let interface: Vec<Claim> = self.own_crate.as_ref().zip(self.holder()).map_or_default(|(krate, named)| {
            let holding = krate.below(Kind::Type, &[named]);
            let mentioned = path.names().map(|held| krate.below(Kind::Term, &[held.text()]));
            mentioned.map(|held| Claim::new(holding.clone(), Relation::Mentions, held, Line::default())).collect()
        });
        let sightings: Vec<Claim> = path
            .names()
            .skip(1)
            .filter_map(|named| self.sighting(first.as_ref()?, Step::of(Kind::Term, &named.text()), named.line()))
            .chain(interface)
            .collect();
        self.claims.gathering(sightings);
        Descent::Into
    }

    fn implementation(&mut self, item: Impl<'_>) -> Descent {
        let holder = item.ty().path().and_then(|path| path.names().next_back()).map(Name::text);
        let members = item.implemented().map_or(Members::Marked, |_| Members::Every);
        self.holding(holder, members)
    }

    fn left_implementation(&mut self, _: Impl<'_>) {
        self.holders.pop();
    }

    fn structure(&mut self, item: Struct<'_>) -> Descent {
        self.holding(Some(item.name().text()), Members::Marked)
    }

    fn left_structure(&mut self, _: Struct<'_>) {
        self.holders.pop();
    }

    fn enumeration(&mut self, item: Enum<'_>) -> Descent {
        self.holding(Some(item.name().text()), Members::Every)
    }

    fn left_enumeration(&mut self, _: Enum<'_>) {
        self.holders.pop();
    }

    fn item_trait(&mut self, item: Trait<'_>) -> Descent {
        self.holding(Some(item.name().text()), Members::Every)
    }

    fn left_item_trait(&mut self, _: Trait<'_>) {
        self.holders.pop();
    }

    fn function(&mut self, function: Function<'_>) -> Descent {
        match function.held() {
            Held::Member => self.seeing(function.visibility()),
            Held::Free | Held::Declared => Descent::Into,
        }
    }

    fn left_function(&mut self, function: Function<'_>) {
        match function.held() {
            Held::Member => {
                self.sights.pop();
            }
            Held::Free | Held::Declared => {}
        }
    }

    fn field(&mut self, field: Field<'_>) -> Descent {
        self.seeing(field.visibility())
    }

    fn left_field(&mut self, _: Field<'_>) {
        self.sights.pop();
    }

    fn block(&mut self, _: Block<'_>) -> Descent {
        self.sighted(Sight::Hidden)
    }

    fn left_block(&mut self, _: Block<'_>) {
        self.sights.pop();
    }

    fn macro_called(&mut self, invocation: Macro<'_>) -> Expanded {
        let named = invocation.absolutes().into_iter();
        let line = invocation.line();
        let sightings: Vec<Claim> = named
            .filter_map(|absolute| self.sighting(&absolute.root, Step::of(Kind::Macro, &absolute.leaf), line))
            .collect();
        self.claims.gathering(sightings);
        Expanded::Surface
    }
}

impl<'file> Lint<'file> for PublicSurface<'file> {
    const HEADLINE: &'static str = "a crate exports exactly what another crate uses";

    fn new(source: &'file Source) -> PublicSurface<'file> {
        let own_crate = source.compiled();
        let claims = Gathered::default();
        let reader = Reader::from(source.place());
        PublicSurface { source, reader, own_crate, claims, holders: Vec::new(), sights: Vec::new() }
    }
}

impl<'file> Graph<'file> for PublicSurface<'file> {
    fn claimed(&self, _source: &'file Source) -> Claims {
        Claims::of(self.claims.iter().cloned())
    }

    fn judged(graph: &Resolved, _: &[Arc<Package>]) -> Vec<Finding> {
        Surface::of(graph).found()
    }
}

#[derive(Debug)]
struct Sighted<'held> {
    krate: Named,
    reached: &'held Named,
    reader: Reader,
}

#[derive(Debug)]
struct Interfaced<'held> {
    krate: Named,
    holder: &'held Named,
    held: &'held Named,
}

#[derive(Debug)]
struct Exported<'held> {
    krate: Named,
    named: &'held Named,
    line: Line,
    path: Arc<Location>,
}

#[derive(Debug, Default)]
struct Surface<'held> {
    sightings: Gathered<Sighted<'held>>,
    interface: Gathered<Interfaced<'held>>,
    exports: Gathered<Exported<'held>>,
}

impl<'held> Surface<'held> {
    fn of(resolved: &'held Resolved) -> Surface<'held> {
        let exports = resolved.stated(Relation::Exports).map(|row| {
            let krate = resolved.item(row.subject).crated(Grain::Whole);
            let path = Arc::clone(&resolved.filing(row.file).path);
            Exported { krate, named: resolved.item(row.object), line: row.line, path }
        });
        let seen = resolved.stated(Relation::Names(Anchor::Known)).chain(resolved.stated(Relation::Mentions));
        let sightings = seen.filter_map(|row| {
            let filing = resolved.filing(row.file);
            let (holder, reached) = (resolved.item(row.subject), resolved.item(row.object));
            let krate = reached.crated(Grain::Whole);
            let vantage = match holder.sibling(reached) {
                Some(_own) => Vantage::Owned,
                None => Vantage::Foreign,
            };
            let elsewhere = Some(krate).filter(|named| Some(named) != filing.compiled.as_ref());
            let sighted = holder.placed().and(elsewhere);
            let reader = Reader::of(filing.place, reached);
            sighted.map(|outside| Sighted { krate: outside, reached, reader: reader.read(vantage) })
        });
        let interface = resolved.stated(Relation::Mentions).filter_map(|row| {
            let holding = resolved.item(row.subject).kinded(Kind::Type);
            let held = resolved.item(row.object);
            holding.map(|holder| Interfaced { krate: holder.crated(Grain::Whole), holder, held })
        });
        Surface { sightings: sightings.collect(), interface: interface.collect(), exports: exports.collect() }
    }

    fn live(
        named: &Edges<&'held str, &'held str>,
        interface: Option<&Edges<&'held str, &'held str>>,
        krate: &Named,
    ) -> BTreeSet<&'held str> {
        let start = named.targets(&krate.shown()).into_iter().flatten();
        let empty = Edges::default();
        interface.unwrap_or(&empty).reachable(start).into_iter().copied().collect()
    }

    fn found(&self) -> Vec<Finding> {
        let mut reading: Vec<(&Named, Reader)> =
            self.sightings.iter().map(|sighted| (&sighted.krate, sighted.reader.read(Vantage::Foreign))).collect();
        reading.sort_by(|(named, earlier), (other, later)| named.cmp(other).then(earlier.cmp(later)));
        let classes: BTreeMap<&Named, Reader> = reading.into_iter().collect();
        let counted: Vec<&Sighted<'held>> = self
            .sightings
            .iter()
            .filter(|sighted| classes.get(&sighted.krate).and_then(|class| sighted.reader.counts(*class)).is_some())
            .collect();
        let named: Edges<&str, &str> = Edges::total(
            counted.iter().filter(|sighted| sighted.reached.kinded(Kind::Crate).is_none()).flat_map(|sighted| {
                let steps = sighted.reached.steps().iter();
                steps.map(|step| Edges::edge(sighted.krate.shown(), step.shown())).collect::<Vec<Edges<_, _>>>()
            }),
        );
        let globbed: BTreeSet<&Named> = counted
            .iter()
            .filter_map(|sighted| sighted.reached.kinded(Kind::Crate).map(|_glob| &sighted.krate))
            .collect();
        let interface: BTreeMap<&Named, Edges<&str, &str>> = Measure::total(self.interface.iter().map(|interfaced| {
            BTreeMap::from([(&interfaced.krate, Edges::edge(interfaced.holder.shown(), interfaced.held.shown()))])
        }));
        let exporters: BTreeSet<&Named> =
            self.exports.iter().map(|exported| &exported.krate).filter(|krate| !globbed.contains(*krate)).collect();
        let live: BTreeMap<&Named, BTreeSet<&str>> =
            exporters.into_iter().map(|krate| (krate, Surface::live(&named, interface.get(krate), krate))).collect();
        self.exports
            .iter()
            .filter_map(|exported| {
                let name = exported.named.shown();
                let unnamed = live.get(&exported.krate).filter(|names| !names.contains(name));
                unnamed.map(|_unnamed| {
                    exported
                        .line
                        .found(
                            format_args!("{name} is exported but no other crate names it"),
                            "export it when a user appears",
                        )
                        .in_file(PublicSurface::HEADLINE, &exported.path)
                })
            })
            .collect()
    }
}

impl From<Place> for Reader {
    fn from(place: Place) -> Reader {
        match place {
            Place::Shipped => Reader::Shipped,
            Place::Tests => Reader::Tests,
            Place::Elsewhere => Reader::Neither,
        }
    }
}
