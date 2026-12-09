use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::{iter, mem, slice};

use file_ports::Location;
use newtype::Wrapping;

use pipeline::{Edges, Gathered, Measure};

use crate::claims::{Anchor, Claim, Claimed, Claims, Filed, Grain, Item as Named, Kind, Read, Relation};
use crate::finding::{Finding, Findings, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::Lint;
use crate::model::{
    Block, Enum, Field, File, Function, Held, Impl, Item, Items, Macro, Module, Name, Reach, Struct, Trait, Use,
    Visibility,
};
use crate::source::{Place, Source};
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) enum SurfaceFact {
    Export { crate_name: String, name: String, line: usize },
    Sighting { crate_name: String, reached: Reached, line: usize },
    Interface { crate_name: String, holder: String, held: String },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Reached {
    Named(String),
    Glob,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Reader {
    Neither,
    Own,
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
    own_crate: Option<String>,
    facts: Gathered<SurfaceFact>,
    holders: Vec<Holder>,
    sights: Vec<Sight>,
}

#[derive(Debug)]
struct Holder {
    name: Option<String>,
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
            (Reader::Neither | Reader::Own | Reader::Tests | Reader::Shipped, _) => self,
        }
    }

    fn counts(self, class: Reader) -> Option<Reader> {
        let read = class != Reader::Neither && (self == class || self == Reader::Own);
        read.then_some(self)
    }
}

impl PublicSurface<'_> {
    const DERIVE: &'static str = "proc_macro_derive";

    fn sighting(&self, first: Option<String>, reached: Reached, line: usize) -> Option<SurfaceFact> {
        let foreign = first.filter(|named| Some(named) != self.own_crate.as_ref());
        foreign.map(|crate_name| SurfaceFact::Sighting { crate_name, reached, line })
    }

    fn exports(&mut self, crate_name: &str, items: Items<'_>) {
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
        let facts: Vec<SurfaceFact> = levels
            .flatten()
            .flat_map(|scope| scope.iter().flat_map(|item| PublicSurface::names(crate_name, item)))
            .collect();
        self.facts.gathering(facts);
    }

    fn names(crate_name: &str, item: Item<'_>) -> Vec<SurfaceFact> {
        let export = |name: String, line: usize| SurfaceFact::Export { crate_name: crate_name.to_owned(), name, line };
        let head = item.head().filter(|head| head.visibility.reach() == Reach::Exported);
        let imported = head.and(item.import()).map(|used| {
            let bound = used.leaves().into_iter().filter_map(|leaf| leaf.end().bound);
            bound.map(|name| export(name.text(), name.line())).collect()
        });
        let derived = head.and_then(|exported| exported.attributes.derives(PublicSurface::DERIVE).into_iter().next());
        let named = derived
            .map(|word| export(word.text(), word.line()))
            .or_else(|| head.and_then(|exported| exported.name).map(|name| export(name.text(), name.line())));
        imported.unwrap_or_else(|| named.into_iter().collect())
    }

    fn holding(&mut self, name: Option<String>, members: Members) -> Descent {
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

    fn holder(&self) -> Option<String> {
        let shown = self.sights.iter().all(|sight| *sight == Sight::Shown);
        self.holders.last().and_then(|holder| holder.name.clone()).filter(|_| shown)
    }
}

impl Hooks for PublicSurface<'_> {
    fn file(&mut self, file: File<'_>) -> Descent {
        let exporting = self.source.module().reach().exported().and(self.own_crate.clone());
        exporting.map_or_default(|crate_name| self.exports(&crate_name, file.items()));
        Descent::from(Some(self.reader).filter(|reader| *reader != Reader::Neither))
    }

    fn import(&mut self, item: Use<'_>) -> Descent {
        let sightings: Vec<SurfaceFact> = item
            .leaves()
            .iter()
            .flat_map(|leaf| {
                let first = leaf.path().first().copied().map(Name::text);
                let end = leaf.end().original;
                let reached = end.map_or(Reached::Glob, |name| Reached::Named(name.text()));
                let ending = end.map_or(item.line(), Name::line);
                let modules = leaf.path().iter().skip(1).map(|module| (Reached::Named(module.text()), module.line()));
                let every = modules.chain([(reached, ending)]);
                every.filter_map(|(named, line)| self.sighting(first.clone(), named, line)).collect::<Vec<_>>()
            })
            .collect();
        self.facts.gathering(sightings);
        Descent::Over
    }

    fn path(&mut self, path: crate::model::Path<'_>) -> Descent {
        let first = path.names().next().map(Name::text);
        let interface: Vec<SurfaceFact> =
            self.own_crate.clone().zip(self.holder()).map_or_default(|(crate_name, named)| {
                path.names()
                    .map(|held| SurfaceFact::Interface {
                        crate_name: crate_name.clone(),
                        holder: named.clone(),
                        held: held.text(),
                    })
                    .collect()
            });
        let sightings: Vec<SurfaceFact> = path
            .names()
            .skip(1)
            .filter_map(|named| self.sighting(first.clone(), Reached::Named(named.text()), named.line()))
            .chain(interface)
            .collect();
        self.facts.gathering(sightings);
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
        let sightings: Vec<SurfaceFact> = named
            .filter_map(|absolute| self.sighting(Some(absolute.root), Reached::Named(absolute.leaf), line))
            .collect();
        self.facts.gathering(sightings);
        Expanded::Surface
    }
}

impl<'file> Lint<'file> for PublicSurface<'file> {
    const HEADLINE: &'static str = "a crate exports exactly what another crate uses";

    type Fact = Findings;

    fn new(source: &'file Source) -> PublicSurface<'file> {
        let reader = match source.place() {
            Place::Shipped => Reader::Shipped,
            Place::Tests => Reader::Tests,
            Place::Elsewhere => Reader::Neither,
        };
        let own_crate = source.own_crate();
        let facts = Gathered::default();
        PublicSurface { source, reader, own_crate, facts, holders: Vec::new(), sights: Vec::new() }
    }

    fn fact(self, _: &'file Source) -> Findings {
        Findings::default()
    }

    fn claimed(&self, source: &'file Source) -> Claims {
        let krate = source.package().crate_name();
        let file = Named::file(&krate, source.shown());
        let held = self.facts.iter().map(|fact| match fact {
            SurfaceFact::Export { crate_name, name, line } => {
                let exported = Named::of(Kind::Term, crate_name, slice::from_ref(name));
                Claim::new(Named::of(Kind::Crate, crate_name, &[]), Relation::Exports, exported, *line)
            }
            SurfaceFact::Sighting { crate_name, reached, line } => {
                let naming = Relation::Names(Anchor::Rooted);
                Claim::new(file.clone(), naming, Reached::item(reached, crate_name), *line)
            }
            SurfaceFact::Interface { crate_name, holder, held } => {
                let holding = Named::of(Kind::Type, crate_name, slice::from_ref(holder));
                let mentioned = Named::of(Kind::Term, crate_name, slice::from_ref(held));
                Claim::new(holding, Relation::Mentions, mentioned, 0)
            }
        });
        Claims::of(held)
    }

    fn judged(claimed: &Claimed, _: &[Arc<Package>]) -> Vec<Finding> {
        Surface::of(claimed).found()
    }
}

impl Reached {
    fn item(&self, krate: &str) -> Named {
        match self {
            Reached::Named(name) => Named::of(Kind::Term, krate, slice::from_ref(name)),
            Reached::Glob => Named::of(Kind::Crate, krate, &[]),
        }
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
    claim: &'held Claim,
    path: Arc<Location>,
}

#[derive(Debug, Default)]
struct Surface<'held> {
    sightings: Gathered<Sighted<'held>>,
    interface: Gathered<Interfaced<'held>>,
    exports: Gathered<Exported<'held>>,
}

impl<'held> Surface<'held> {
    fn of(claimed: &'held Claimed) -> Surface<'held> {
        let mut read: Vec<Surface<'held>> = claimed.files().map(|filed| Surface::read(&filed)).collect();
        Surface {
            sightings: Measure::total(read.iter_mut().map(|each| mem::take(&mut each.sightings))),
            interface: Measure::total(read.iter_mut().map(|each| mem::take(&mut each.interface))),
            exports: Measure::total(read.iter_mut().map(|each| mem::take(&mut each.exports))),
        }
    }

    fn read(filed: &Filed<'held>) -> Surface<'held> {
        let shown = filed.shown();
        let reader = Reader::of(filed.situation());
        let exports = filed.claims.stated(Relation::Exports).map(|claim| {
            let krate = claim.subject.crated(Grain::Whole);
            Exported { krate, claim, path: Arc::clone(&shown) }
        });
        let compiled = filed.compiled().cloned();
        let sightings = filed.claims.stated(Relation::Names(Anchor::Rooted)).filter_map(|claim| {
            let krate = claim.object.crated(Grain::Whole);
            let vantage = match claim.subject.sibling(&claim.object) {
                Some(_own) => Vantage::Owned,
                None => Vantage::Foreign,
            };
            let elsewhere = Some(krate).filter(|named| Some(named) != compiled.as_ref());
            let sighted = claim.subject.kinded(Kind::File).and(elsewhere);
            sighted.map(|outside| Sighted { krate: outside, reached: &claim.object, reader: reader.read(vantage) })
        });
        let interface = filed.claims.stated(Relation::Mentions).filter_map(|claim| {
            let holding = claim.subject.kinded(Kind::Type);
            holding.map(|holder| Interfaced { krate: holder.crated(Grain::Whole), holder, held: &claim.object })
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
            counted
                .iter()
                .filter(|sighted| sighted.reached.kinded(Kind::Crate).is_none())
                .map(|sighted| Edges::edge(sighted.krate.shown(), sighted.reached.shown())),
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
                let name = exported.claim.object.shown();
                let unnamed = live.get(&exported.krate).filter(|names| !names.contains(name));
                unnamed.map(|_unnamed| {
                    Found::at(
                        *exported.claim.line.inner(),
                        format_args!("{name} is exported but no other crate names it"),
                        "export it when a user appears",
                    )
                    .in_file(PublicSurface::HEADLINE, &exported.path)
                })
            })
            .collect()
    }
}

impl Reader {
    fn of(read: Read) -> Reader {
        match read {
            Read::Shipped => Reader::Shipped,
            Read::Tests => Reader::Tests,
            Read::Elsewhere => Reader::Neither,
        }
    }
}
