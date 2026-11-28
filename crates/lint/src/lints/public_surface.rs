use std::collections::{BTreeMap, BTreeSet};
use std::iter;
use std::path::Path;
use std::sync::Arc;

use pipeline::{Edges, Measure};
use proc_macro2::Ident;
use syn::{
    Block, Field, ImplItemFn, Item, ItemEnum, ItemImpl, ItemStruct, ItemTrait, ItemUse, Macro, Type, Visibility,
};

use crate::finding::{Finding, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::lint::{Fact, Lint, Reads};
use crate::source::{Place, Source};
use crate::use_leaf::UseLeaf;
use crate::workspace::Package;

#[derive(Debug)]
pub(crate) enum SurfaceFact {
    Export { crate_name: String, name: String, path: Arc<Path>, line: usize },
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
    Shipped,
    Tests,
    Neither,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
enum Used {
    #[default]
    Unused,
    Named,
    Globbed,
}

#[derive(Debug, Measure)]
pub(crate) struct SurfaceFacts(Vec<SurfaceFact>);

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
    fn sight(self, visibility: &Visibility) -> Sight {
        match (self, visibility) {
            (Members::Every, _) | (Members::Marked, Visibility::Public(_)) => Sight::Shown,
            (Members::Marked, Visibility::Restricted(_) | Visibility::Inherited) => Sight::Hidden,
        }
    }
}

impl Used {
    fn of(reached: &Reached, reader: Reader) -> Used {
        match (reached, reader) {
            (_, Reader::Tests | Reader::Neither) => Used::Unused,
            (Reached::Named(_), Reader::Shipped) => Used::Named,
            (Reached::Glob, Reader::Shipped) => Used::Globbed,
        }
    }
}

impl PublicSurface<'_> {
    fn sighting(&self, first: Option<&Ident>, reached: Reached) -> Option<SurfaceFact> {
        let foreign = first.map(Ident::to_string).filter(|named| Some(named) != self.own_crate.as_ref());
        foreign.map(|crate_name| SurfaceFact::Sighting { crate_name, reached, reader: self.reader })
    }

    fn exports(&mut self, items: &[Item]) {
        let crate_name = self.source.package().crate_name();
        let path = self.source.shown();
        let exported = items.iter().flat_map(|item| match item {
            Item::Use(used) if matches!(used.vis, Visibility::Public(_)) => {
                UseLeaf::of_tree(&used.tree).into_iter().filter_map(|leaf| leaf.end().bound()).collect()
            }
            Item::Mod(module) if matches!(module.vis, Visibility::Public(_)) => vec![&module.ident],
            _ => Vec::new(),
        });
        let facts: Vec<SurfaceFact> = exported
            .map(|ident| SurfaceFact::Export {
                crate_name: crate_name.clone(),
                name: ident.to_string(),
                path: Arc::clone(path),
                line: ident.span().start().line,
            })
            .collect();
        self.facts.extend(facts);
    }

    fn holding(&mut self, name: Option<String>, members: Members) -> Descent {
        self.holders.push(Holder { name, members });
        Descent::Into
    }

    fn released(&mut self) {
        self.holders.pop();
    }

    fn seeing(&mut self, visibility: &Visibility) -> Descent {
        let members = self.holders.last().map_or(Members::Marked, |holder| holder.members);
        self.sighted(members.sight(visibility))
    }

    fn sighted(&mut self, sight: Sight) -> Descent {
        self.sights.push(sight);
        Descent::Into
    }

    fn unseen(&mut self) {
        self.sights.pop();
    }

    fn holder(&self) -> Option<String> {
        let shown = self.sights.iter().all(|sight| *sight == Sight::Shown);
        self.holders.last().and_then(|holder| holder.name.clone()).filter(|_| shown)
    }
}

impl Hooks for PublicSurface<'_> {
    fn file(&mut self, file: &syn::File) -> Descent {
        self.source.library_root().map_or_default(|()| self.exports(&file.items));
        Descent::from((self.reader != Reader::Neither).then_some(()))
    }

    fn item_use(&mut self, item: &ItemUse) -> Descent {
        let sightings: Vec<SurfaceFact> = UseLeaf::of_tree(&item.tree)
            .iter()
            .flat_map(|leaf| {
                let first = leaf.path().first().copied();
                let reached = leaf.end().original().map_or(Reached::Glob, |name| Reached::Named(name.to_string()));
                let module =
                    leaf.path().get(1).and_then(|module| self.sighting(first, Reached::Named(module.to_string())));
                self.sighting(first, reached).into_iter().chain(module)
            })
            .collect();
        self.facts.extend(sightings);
        Descent::Over
    }

    fn path(&mut self, path: &syn::Path) -> Descent {
        let first = path.segments.first().map(|segment| &segment.ident);
        let second = path.segments.iter().nth(1);
        let sighting = second.and_then(|named| self.sighting(first, Reached::Named(named.ident.to_string())));
        let interface: Vec<SurfaceFact> =
            self.own_crate.clone().zip(self.holder()).map_or_default(|(crate_name, named)| {
                path.segments
                    .iter()
                    .map(|segment| SurfaceFact::Interface {
                        crate_name: crate_name.clone(),
                        holder: named.clone(),
                        held: segment.ident.to_string(),
                    })
                    .collect()
            });
        self.facts.extend(sighting.into_iter().chain(interface));
        Descent::Into
    }

    fn item_impl(&mut self, item: &ItemImpl) -> Descent {
        let holder = match &*item.self_ty {
            Type::Path(implemented) => implemented.path.segments.last().map(|last| last.ident.to_string()),
            _ => None,
        };
        let members = item.trait_.as_ref().map_or(Members::Marked, |_| Members::Every);
        self.holding(holder, members)
    }

    fn left_item_impl(&mut self, _: &ItemImpl) {
        self.released();
    }

    fn item_struct(&mut self, item: &ItemStruct) -> Descent {
        self.holding(Some(item.ident.to_string()), Members::Marked)
    }

    fn left_item_struct(&mut self, _: &ItemStruct) {
        self.released();
    }

    fn item_enum(&mut self, item: &ItemEnum) -> Descent {
        self.holding(Some(item.ident.to_string()), Members::Every)
    }

    fn left_item_enum(&mut self, _: &ItemEnum) {
        self.released();
    }

    fn item_trait(&mut self, item: &ItemTrait) -> Descent {
        self.holding(Some(item.ident.to_string()), Members::Every)
    }

    fn left_item_trait(&mut self, _: &ItemTrait) {
        self.released();
    }

    fn impl_item_fn(&mut self, function: &ImplItemFn) -> Descent {
        self.seeing(&function.vis)
    }

    fn left_impl_item_fn(&mut self, _: &ImplItemFn) {
        self.unseen();
    }

    fn field(&mut self, field: &Field) -> Descent {
        self.seeing(&field.vis)
    }

    fn left_field(&mut self, _: &Field) {
        self.unseen();
    }

    fn block(&mut self, _: &Block) -> Descent {
        self.sighted(Sight::Hidden)
    }

    fn left_block(&mut self, _: &Block) {
        self.unseen();
    }

    fn macro_called(&mut self, _: &Macro) -> Expanded {
        Expanded::Surface
    }
}

impl<'file> Lint<'file> for PublicSurface<'file> {
    const HEADLINE: &'static str = "a crate exports exactly what another crate uses";
    const READS: Reads = Reads::Every;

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
        let tested = (self.reader == Reader::Tests).then(|| self.source.package().crate_name());
        let kept = self.facts.into_iter().filter(|fact| match (fact, &tested) {
            (SurfaceFact::Sighting { crate_name, .. }, Some(own)) => crate_name == own,
            _ => true,
        });
        SurfaceFacts(kept.collect())
    }
}

impl SurfaceFacts {
    fn live<'facts>(
        named: &'facts Edges<&'facts str, &'facts str>,
        interface: Option<&'facts Edges<&'facts str, &'facts str>>,
        crate_name: &'facts str,
    ) -> BTreeSet<&'facts str> {
        let start: BTreeSet<&str> = named.targets(&crate_name).into_iter().flatten().copied().collect();
        iter::successors(Some(start), |known| {
            let held = known.iter().filter_map(|holder| interface?.targets(holder)).flatten();
            let grown: BTreeSet<&str> = known.iter().chain(held).copied().collect();
            (grown.len() > known.len()).then_some(grown)
        })
        .last()
        .unwrap_or_default()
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
        let named: Edges<&str, &str> =
            Edges::total(sightings.iter().filter_map(|(crate_name, reached, _)| match reached {
                Reached::Named(name) => Some(Edges::edge(*crate_name, name.as_str())),
                Reached::Glob => None,
            }));
        let interface: BTreeMap<&str, Edges<&str, &str>> =
            Measure::total(self.0.iter().filter_map(|fact| match fact {
                SurfaceFact::Interface { crate_name, holder, held } => {
                    Some(BTreeMap::from([(crate_name.as_str(), Edges::edge(holder.as_str(), held.as_str()))]))
                }
                SurfaceFact::Export { .. } | SurfaceFact::Sighting { .. } => None,
            }));
        let used =
            sightings.iter().fold(BTreeMap::new(), |mut used: BTreeMap<&str, Used>, (crate_name, reached, reader)| {
                let entry = used.entry(crate_name).or_default();
                *entry = (*entry).max(Used::of(reached, *reader));
                used
            });
        let exported: BTreeSet<&str> = self
            .0
            .iter()
            .filter_map(|fact| match fact {
                SurfaceFact::Export { crate_name, .. } => Some(crate_name.as_str()),
                SurfaceFact::Sighting { .. } | SurfaceFact::Interface { .. } => None,
            })
            .collect();
        let live: BTreeMap<&str, BTreeSet<&str>> = exported
            .into_iter()
            .map(|crate_name| (crate_name, SurfaceFacts::live(&named, interface.get(crate_name), crate_name)))
            .collect();
        self.0
            .iter()
            .filter_map(|fact| match fact {
                SurfaceFact::Export { crate_name, name, path, line } => {
                    let named_only = used.get(crate_name.as_str()).filter(|reach| **reach == Used::Named);
                    let unnamed = named_only
                        .and_then(|_| live.get(crate_name.as_str()))
                        .filter(|names| !names.contains(name.as_str()));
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
