use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;

use invariants::Ignoring;
use pipeline::{Edges, Measure};
use proc_macro2::Ident;
use syn::punctuated::Punctuated;
use syn::{
    Attribute, Block, Field, ImplItemFn, Item, ItemEnum, ItemImpl, ItemStruct, ItemTrait, ItemUse, Macro, Meta, Token,
    Type, Visibility,
};

use crate::finding::{Finding, Found};
use crate::hooks::{Descent, Expanded, Hooks};
use crate::ignored::Ignored;
use crate::lint::{Fact, Lint, Reads};
use crate::source::{Place, Reach, Source};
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
    fn sight(self, visibility: &Visibility) -> Sight {
        match (self, visibility) {
            (Members::Every, _) | (Members::Marked, Visibility::Public(_)) => Sight::Shown,
            (Members::Marked, Visibility::Restricted(_) | Visibility::Inherited) => Sight::Hidden,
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

    fn sighting(&self, first: Option<&Ident>, reached: Reached) -> Option<SurfaceFact> {
        let foreign = first.map(Ident::to_string).filter(|named| Some(named) != self.own_crate.as_ref());
        foreign.map(|crate_name| SurfaceFact::Sighting { crate_name, reached, reader: self.reader })
    }

    fn exports(&mut self, crate_name: &str, items: &[Item]) {
        let path = self.source.shown();
        let facts: Vec<SurfaceFact> = PublicSurface::exported(items)
            .into_iter()
            .map(|ident| SurfaceFact::Export {
                crate_name: crate_name.to_owned(),
                name: ident.to_string(),
                path: Arc::clone(path),
                line: ident.span().start().line,
            })
            .collect();
        self.facts.extend(facts);
    }

    fn exported(items: &[Item]) -> Vec<Ident> {
        items
            .iter()
            .flat_map(|item| match item {
                Item::Use(used) => PublicSurface::shown(&used.vis).map_or_default(|_exported| {
                    UseLeaf::of_tree(&used.tree).into_iter().filter_map(|leaf| leaf.end().bound.cloned()).collect()
                }),
                Item::Mod(module) => PublicSurface::shown(&module.vis).map_or_default(|_exported| {
                    let inner = module.content.as_ref().map_or_default(|(_, inner)| PublicSurface::exported(inner));
                    [module.ident.clone()].into_iter().chain(inner).collect()
                }),
                Item::Const(constant) => PublicSurface::named(&constant.vis, &constant.ident),
                Item::Enum(declared) => PublicSurface::named(&declared.vis, &declared.ident),
                Item::Fn(function) => {
                    let derived = PublicSurface::derived(&function.attrs);
                    PublicSurface::named(&function.vis, derived.as_ref().unwrap_or(&function.sig.ident))
                }
                Item::Static(declared) => PublicSurface::named(&declared.vis, &declared.ident),
                Item::Struct(declared) => PublicSurface::named(&declared.vis, &declared.ident),
                Item::Trait(declared) => PublicSurface::named(&declared.vis, &declared.ident),
                Item::TraitAlias(declared) => PublicSurface::named(&declared.vis, &declared.ident),
                Item::Type(declared) => PublicSurface::named(&declared.vis, &declared.ident),
                Item::Union(declared) => PublicSurface::named(&declared.vis, &declared.ident),
                _ => Vec::new(),
            })
            .collect()
    }

    fn named(visibility: &Visibility, ident: &Ident) -> Vec<Ident> {
        PublicSurface::shown(visibility).map_or_default(|_exported| vec![ident.clone()])
    }

    fn derived(attributes: &[Attribute]) -> Option<Ident> {
        let derive = attributes.iter().find(|attribute| attribute.path().is_ident(PublicSurface::DERIVE))?;
        let named =
            derive.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated).ignoring(Ignored::Unparsed)?;
        named.first().and_then(|first| first.path().get_ident().cloned())
    }

    fn shown(visibility: &Visibility) -> Option<Reach> {
        Reach::of(visibility).exported()
    }

    fn holding(&mut self, name: Option<String>, members: Members) -> Descent {
        self.holders.push(Holder { name, members });
        Descent::Into
    }

    fn seeing(&mut self, visibility: &Visibility) -> Descent {
        let members = self.holders.last().map_or(Members::Marked, |holder| holder.members);
        self.sighted(members.sight(visibility))
    }

    fn sighted(&mut self, sight: Sight) -> Descent {
        self.sights.push(sight);
        Descent::Into
    }

    fn holder(&self) -> Option<String> {
        let shown = self.sights.iter().all(|sight| *sight == Sight::Shown);
        self.holders.last().and_then(|holder| holder.name.clone()).filter(|_| shown)
    }
}

#[derive::hooked]
impl Hooks for PublicSurface<'_> {
    fn file(&mut self, file: &syn::File) -> Descent {
        let exporting = self.source.module().reach().exported().and(self.own_crate.clone());
        exporting.map_or_default(|crate_name| self.exports(&crate_name, &file.items));
        Descent::from(Some(self.reader).filter(|reader| *reader != Reader::Neither))
    }

    fn item_use(&mut self, item: &ItemUse) -> Descent {
        let sightings: Vec<SurfaceFact> = UseLeaf::of_tree(&item.tree)
            .iter()
            .flat_map(|leaf| {
                let first = leaf.path().first().copied();
                let reached = leaf.end().original.map_or(Reached::Glob, |name| Reached::Named(name.to_string()));
                let modules = leaf.path().iter().skip(1).map(|module| Reached::Named(module.to_string()));
                modules.chain([reached]).filter_map(|named| self.sighting(first, named)).collect::<Vec<_>>()
            })
            .collect();
        self.facts.extend(sightings);
        Descent::Over
    }

    fn path(&mut self, path: &syn::Path) -> Descent {
        let first = path.segments.first().map(|segment| &segment.ident);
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
        let sightings: Vec<SurfaceFact> = path
            .segments
            .iter()
            .skip(1)
            .filter_map(|named| self.sighting(first, Reached::Named(named.ident.to_string())))
            .chain(interface)
            .collect();
        self.facts.extend(sightings);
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
        self.holders.pop();
    }

    fn item_struct(&mut self, item: &ItemStruct) -> Descent {
        self.holding(Some(item.ident.to_string()), Members::Marked)
    }

    fn left_item_struct(&mut self, _: &ItemStruct) {
        self.holders.pop();
    }

    fn item_enum(&mut self, item: &ItemEnum) -> Descent {
        self.holding(Some(item.ident.to_string()), Members::Every)
    }

    fn left_item_enum(&mut self, _: &ItemEnum) {
        self.holders.pop();
    }

    fn item_trait(&mut self, item: &ItemTrait) -> Descent {
        self.holding(Some(item.ident.to_string()), Members::Every)
    }

    fn left_item_trait(&mut self, _: &ItemTrait) {
        self.holders.pop();
    }

    fn impl_item_fn(&mut self, function: &ImplItemFn) -> Descent {
        self.seeing(&function.vis)
    }

    fn left_impl_item_fn(&mut self, _: &ImplItemFn) {
        self.sights.pop();
    }

    fn field(&mut self, field: &Field) -> Descent {
        self.seeing(&field.vis)
    }

    fn left_field(&mut self, _: &Field) {
        self.sights.pop();
    }

    fn block(&mut self, _: &Block) -> Descent {
        self.sighted(Sight::Hidden)
    }

    fn left_block(&mut self, _: &Block) {
        self.sights.pop();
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
        let start = named.targets(&crate_name).into_iter().flatten().copied();
        start.fold(BTreeSet::new(), |known, name| SurfaceFacts::reached(interface, known, name))
    }

    fn reached<'facts>(
        interface: Option<&'facts Edges<&'facts str, &'facts str>>,
        mut known: BTreeSet<&'facts str>,
        holder: &'facts str,
    ) -> BTreeSet<&'facts str> {
        let fresh = known.insert(holder).then_some(interface).flatten();
        let held = fresh.and_then(|edges| edges.targets(&holder)).into_iter().flatten().copied();
        held.fold(known, |reach, next| SurfaceFacts::reached(interface, reach, next))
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
        let classes =
            sightings.iter().fold(BTreeMap::new(), |mut classes: BTreeMap<&str, Reader>, (crate_name, _, reader)| {
                let entry = classes.entry(crate_name).or_insert(Reader::Neither);
                *entry = (*entry).max(reader.foreign());
                classes
            });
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
