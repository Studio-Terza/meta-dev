use std::collections::{BTreeMap, BTreeSet};
use std::iter;
use std::sync::Arc;

use file_ports::Location;

use pipeline::{Edges, Measure};

use crate::finding::{Finding, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::{Fact, Lint};
use crate::model::{
    Block, Enum, Field, File, Function, Held, Impl, Item, Items, Macro, Module, Name, Reach, Struct, Trait, Use,
    Visibility,
};
use crate::source::{Place, Source};
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) enum SurfaceFact {
    Export { crate_name: String, name: String, path: Arc<Location>, line: usize },
    Sighting { crate_name: String, reached: Reached, reader: Reader },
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

pipeline::measured! {
    #[derive(Debug)]
    pub(crate) struct SurfaceFacts(Vec<SurfaceFact>);
}

#[derive(Debug)]
pub(crate) struct PublicSurface<'file> {
    source: &'file Source,
    reader: Reader,
    own_crate: Option<String>,
    facts: Vec<SurfaceFact>,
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
    fn foreign(self) -> Reader {
        match self {
            Reader::Own => Reader::Neither,
            Reader::Neither | Reader::Tests | Reader::Shipped => self,
        }
    }

    fn counts(self, class: Reader) -> Option<Reader> {
        let read = class != Reader::Neither && (self == class || self == Reader::Own);
        read.then_some(self)
    }
}

impl PublicSurface<'_> {
    const DERIVE: &'static str = "proc_macro_derive";

    fn sighting(&self, first: Option<String>, reached: Reached) -> Option<SurfaceFact> {
        let foreign = first.filter(|named| Some(named) != self.own_crate.as_ref());
        foreign.map(|crate_name| SurfaceFact::Sighting { crate_name, reached, reader: self.reader })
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
        let facts: Vec<SurfaceFact> =
            levels.flatten().flat_map(|scope| scope.iter().flat_map(|item| self.names(crate_name, item))).collect();
        self.facts.joining(facts);
    }

    fn names(&self, crate_name: &str, item: Item<'_>) -> Vec<SurfaceFact> {
        let export = |name: String, line: usize| SurfaceFact::Export {
            crate_name: crate_name.to_owned(),
            name,
            path: Arc::clone(self.source.shown()),
            line,
        };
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
                let reached = leaf.end().original.map_or(Reached::Glob, |name| Reached::Named(name.text()));
                let modules = leaf.path().iter().skip(1).map(|module| Reached::Named(module.text()));
                modules.chain([reached]).filter_map(|named| self.sighting(first.clone(), named)).collect::<Vec<_>>()
            })
            .collect();
        self.facts.joining(sightings);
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
            .filter_map(|named| self.sighting(first.clone(), Reached::Named(named.text())))
            .chain(interface)
            .collect();
        self.facts.joining(sightings);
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
        let sightings: Vec<SurfaceFact> =
            named.filter_map(|absolute| self.sighting(Some(absolute.root), Reached::Named(absolute.leaf))).collect();
        self.facts.joining(sightings);
        Expanded::Surface
    }
}

impl<'file> Lint<'file> for PublicSurface<'file> {
    const HEADLINE: &'static str = "a crate exports exactly what another crate uses";

    type Fact = SurfaceFacts;

    fn new(source: &'file Source) -> PublicSurface<'file> {
        let reader = match source.place() {
            Place::Shipped => Reader::Shipped,
            Place::Tests => Reader::Tests,
            Place::Elsewhere => Reader::Neither,
        };
        let own_crate = source.own_crate();
        PublicSurface { source, reader, own_crate, facts: Vec::new(), holders: Vec::new(), sights: Vec::new() }
    }

    fn fact(self, _: &'file Source) -> SurfaceFacts {
        let own = self.source.package().crate_name();
        let read = self.facts.into_iter().map(|fact| match fact {
            SurfaceFact::Sighting { crate_name, reached, reader: Reader::Tests } if crate_name == own => {
                SurfaceFact::Sighting { crate_name, reached, reader: Reader::Own }
            }
            other => other,
        });
        SurfaceFacts(read.collect())
    }
}

impl SurfaceFacts {
    fn live<'facts>(
        named: &'facts Edges<&'facts str, &'facts str>,
        interface: Option<&'facts Edges<&'facts str, &'facts str>>,
        crate_name: &'facts str,
    ) -> BTreeSet<&'facts str> {
        let start = named.targets(&crate_name).into_iter().flatten();
        let empty = Edges::default();
        interface.unwrap_or(&empty).reachable(start).into_iter().copied().collect()
    }
}

impl Fact for SurfaceFacts {
    fn findings(self, _: &[Arc<Package>]) -> Vec<Finding> {
        let sightings: Vec<(&str, &Reached, Reader)> = self
            .0
            .iter()
            .filter_map(|fact| match fact {
                SurfaceFact::Sighting { crate_name, reached, reader } => Some((crate_name.as_str(), reached, *reader)),
                SurfaceFact::Export { .. } | SurfaceFact::Interface { .. } => None,
            })
            .collect();
        let reading = sightings.iter().map(|(crate_name, _reached, reader)| (*crate_name, reader.foreign()));
        let crates: BTreeSet<&str> = reading.clone().map(|(crate_name, _reader)| crate_name).collect();
        let classes: BTreeMap<&str, Reader> = crates
            .into_iter()
            .map(|crate_name| {
                let readers = reading.clone().filter(|(named, _reader)| *named == crate_name);
                let class = readers.map(|(_named, reader)| reader).max().unwrap_or(Reader::Neither);
                (crate_name, class)
            })
            .collect();
        let counted: Vec<(&str, &Reached)> = sightings
            .iter()
            .filter_map(|(crate_name, reached, reader)| {
                let read = classes.get(crate_name).and_then(|class| reader.counts(*class));
                read.map(|_reader| (*crate_name, *reached))
            })
            .collect();
        let named: Edges<&str, &str> = Edges::total(counted.iter().filter_map(|(crate_name, reached)| match reached {
            Reached::Named(name) => Some(Edges::edge(*crate_name, name.as_str())),
            Reached::Glob => None,
        }));
        let globbed: BTreeSet<&str> = counted
            .iter()
            .filter_map(|(crate_name, reached)| match reached {
                Reached::Glob => Some(*crate_name),
                Reached::Named(_) => None,
            })
            .collect();
        let interface: BTreeMap<&str, Edges<&str, &str>> =
            Measure::total(self.0.iter().filter_map(|fact| match fact {
                SurfaceFact::Interface { crate_name, holder, held } => {
                    Some(BTreeMap::from([(crate_name.as_str(), Edges::edge(holder.as_str(), held.as_str()))]))
                }
                SurfaceFact::Export { .. } | SurfaceFact::Sighting { .. } => None,
            }));
        let live: BTreeMap<&str, BTreeSet<&str>> = self
            .0
            .iter()
            .filter_map(|fact| match fact {
                SurfaceFact::Export { crate_name, .. } => Some(crate_name.as_str()),
                SurfaceFact::Sighting { .. } | SurfaceFact::Interface { .. } => None,
            })
            .filter(|exporter| !globbed.contains(exporter))
            .collect::<BTreeSet<&str>>()
            .into_iter()
            .map(|exporter| (exporter, SurfaceFacts::live(&named, interface.get(exporter), exporter)))
            .collect();
        self.0
            .iter()
            .filter_map(|fact| match fact {
                SurfaceFact::Export { crate_name, name, path, line } => {
                    let unnamed = live.get(crate_name.as_str()).filter(|names| !names.contains(name.as_str()));
                    unnamed.map(|_| {
                        Found::at(
                            *line,
                            format_args!("{name} is exported but no other crate names it"),
                            "export it when a user appears",
                        )
                        .in_file(PublicSurface::HEADLINE, path)
                    })
                }
                SurfaceFact::Sighting { .. } | SurfaceFact::Interface { .. } => None,
            })
            .collect()
    }
}
