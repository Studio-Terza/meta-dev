mod charter;
mod circled;
mod raw;
mod scope;
mod strays;

use std::collections::{BTreeMap, BTreeSet};
use std::{fmt, slice};

use console_ports::{Argument, Shown};
use petgraph::algo::tarjan_scc;
use petgraph::graphmap::DiGraphMap;
use rustdoc_types::{Crate, Enum, Item, ItemEnum, ItemKind, Struct};

pub use charter::Undocumented;
pub use circled::Circled;
pub use raw::Bared;
use scope::Scope;
pub use strays::Stray;

#[derive(json_derive::Foreign, Debug, serde::Deserialize)]
#[serde(from = "Crate")]
pub struct Documented {
    doc: Crate,
    charter: Charter,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Charter {
    Port,
    Feature,
    Plain,
}

#[derive(Debug)]
pub struct Graph<'doc> {
    features: BTreeSet<Named<'doc>>,
    nodes: BTreeMap<Named<'doc>, ItemKind>,
    arrows: DiGraphMap<Named<'doc>, &'doc str>,
    signatures: Vec<Signature<'doc>>,
    has: BTreeSet<[Named<'doc>; 2]>,
    holds: BTreeSet<[Named<'doc>; 2]>,
    borne: Vec<Borne<'doc>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Named<'doc> {
    Unit,
    Path(&'doc [String]),
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Signature<'doc> {
    name: &'doc str,
    owners: BTreeSet<Named<'doc>>,
    from: BTreeSet<Named<'doc>>,
    output: BTreeSet<Named<'doc>>,
    taken: BTreeSet<Named<'doc>>,
    given: BTreeSet<Named<'doc>>,
    raws: Raws<'doc>,
    at: Place,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Place(String);

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Raws<'doc> {
    charter: Charter,
    worn: Option<Named<'doc>>,
    taken: BTreeSet<Named<'doc>>,
    out: BTreeSet<Named<'doc>>,
    made: BTreeSet<Named<'doc>>,
}

#[derive(Debug)]
struct Borne<'doc> {
    worn: Named<'doc>,
    bearer: Named<'doc>,
    leans: BTreeSet<Named<'doc>>,
    at: Place,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Handed<'graph> {
    by: &'graph Signature<'graph>,
    part: Named<'graph>,
    whole: Named<'graph>,
}

#[derive(Debug, Default)]
struct Stated<'doc> {
    signatures: Vec<Signature<'doc>>,
    has: Vec<[Named<'doc>; 2]>,
    holds: Vec<[Named<'doc>; 2]>,
    borne: Vec<Borne<'doc>>,
}

struct Spelled<'graph>(&'graph BTreeSet<Named<'graph>>);

impl Named<'_> {
    fn home(self) -> Self {
        match self {
            Named::Path([home, ..]) => Named::Path(slice::from_ref(home)),
            Named::Path([]) | Named::Unit => self,
        }
    }
}

impl Named<'_> {
    const LENT: [&'static [&'static str]; 2] = [
        &["alloc::string::String", "str"],
        &["std::path::PathBuf", "std::path::Path", "std::ffi::os_str::OsString", "std::ffi::os_str::OsStr"],
    ];

    fn matching(self, other: Named<'_>) -> Option<Self> {
        let [own, theirs] = [self.to_string(), other.to_string()];
        let lent = |class: &&[&str]| class.contains(&own.as_str()) && class.contains(&theirs.as_str());
        (own == theirs || Named::LENT.iter().any(lent)).then_some(self)
    }
}

impl fmt::Display for Named<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Named::Unit => formatter.write_str("()"),
            Named::Path(path) => formatter.write_str(&path.join("::")),
        }
    }
}

impl fmt::Display for Handed<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Handed { by, part, whole } = self;
        writeln!(formatter, "{}: {} gives out {part}, which {whole} holds", by.at, by.name)
    }
}

impl<'doc> Graph<'doc> {
    const SHOWN: usize = 6;

    #[must_use]
    pub fn of(docs: &'doc [Documented]) -> Graph<'doc> {
        let items = || docs.iter().flat_map(|own| own.doc.index.values().map(move |item| (Scope::of(docs, own), item)));
        let kinds = [ItemKind::Struct, ItemKind::Enum, ItemKind::Trait];
        let kinded = items().filter(|(_, item)| kinds.contains(&item.inner.item_kind()));
        let nodes: BTreeMap<_, _> =
            kinded.filter_map(|(scope, item)| Some((scope.path(item.id)?, item.inner.item_kind()))).collect();
        let stated: Vec<Stated<'_>> = items().map(|(scope, item)| Stated::of(&scope, item)).collect();
        let has = stated.iter().flat_map(|each| each.has.iter().copied()).collect();
        let holds = stated.iter().flat_map(|each| each.holds.iter().copied()).collect();
        let (written, borne): (Vec<_>, Vec<_>) = stated.into_iter().map(|each| (each.signatures, each.borne)).unzip();
        let mut signatures: Vec<Signature<'_>> = written.into_iter().flatten().collect();
        signatures.sort_unstable();
        let chartered = docs.iter().filter(|each| each.charter == Charter::Feature);
        let roots = chartered.filter_map(|each| each.doc.index.get(&each.doc.root)?.name.as_ref());
        let features = roots.map(|root| Named::Path(slice::from_ref(root))).collect();
        let joined = signatures.iter().flat_map(|by| {
            let pairs = by.from.iter().flat_map(|from| by.output.iter().map(move |output| (*from, *output)));
            pairs.filter(|(from, output)| from != output).map(|(from, output)| (from, output, by.name))
        });
        let arrows = joined.filter(|(a, b, _)| nodes.contains_key(a) && nodes.contains_key(b)).collect();
        Graph { features, nodes, arrows, signatures, has, holds, borne: borne.into_iter().flatten().collect() }
    }

    #[must_use]
    pub fn getters(&self) -> BTreeSet<Handed<'_>> {
        let taken = self.signatures.iter().flat_map(|by| by.taken.iter().map(move |whole| (by, *whole)));
        let held = taken.flat_map(|(by, whole)| {
            let parts = self.holds.range([whole, Named::Unit]..).take_while(move |[own, _]| *own == whole);
            parts.map(move |[_, part]| (by, whole, *part))
        });
        let given = held.flat_map(|(by, whole, own)| {
            let parts = by.given.iter().filter(move |part| **part != whole);
            parts.filter_map(move |part| part.matching(own)).map(move |part| Handed { by, part, whole })
        });
        given.collect()
    }

    #[must_use]
    pub fn shown(&self, who: Option<&Argument>) -> Shown {
        let sought = who.map(Argument::to_string);
        let arrows = &self.arrows;
        let traits = self.nodes.values().filter(|kind| **kind == ItemKind::Trait).count();
        let unborne = self.signatures.iter().filter(|by| by.owners.is_empty()).count();
        let cycle = Graph::largest(arrows);
        let without: BTreeSet<_> = cycle
            .iter()
            .map(|node| {
                let mut rest = arrows.clone();
                rest.remove_node(*node);
                (Graph::largest(&rest).len(), *node)
            })
            .collect();
        let counted = [
            format!(
                "types {} traits {traits} signatures {} has {} joined pairs {}\n",
                self.nodes.len() - traits,
                self.signatures.len(),
                self.has.len(),
                arrows.edge_count()
            ),
            format!("impls whose bearer is not a named type: {unborne} signatures\n"),
            format!("largest cycle {}\n", cycle.len()),
        ];
        let held = without.iter().take(Graph::SHOWN).map(|(left, name)| format!("  {left} without {name}\n"));
        let asked = |name: &Named<'_>| matches!(name, Named::Path([.., own]) if Some(own) == sought.as_ref());
        let leaving = arrows.all_edges().filter(|(a, _, _)| asked(a));
        let left = leaving.map(|(a, b, by)| format!("{a} --{by}--> {b}\n"));
        let worn = self.has.iter().filter(|[a, _]| asked(a)).map(|[a, b]| format!("{a} has {b}\n"));
        Shown::said(counted.into_iter().chain(held).chain(left).chain(worn).collect::<String>())
    }

    fn largest<'arrows>(arrows: &DiGraphMap<Named<'arrows>, &str>) -> Vec<Named<'arrows>> {
        tarjan_scc(arrows).into_iter().max_by_key(Vec::len).unwrap_or_default()
    }
}

impl<'doc> Stated<'doc> {
    fn of(scope: &Scope<'doc>, item: &'doc Item) -> Stated<'doc> {
        match &item.inner {
            ItemEnum::Trait(declared) => {
                let me: BTreeSet<_> = scope.path(item.id).into_iter().collect();
                let above = scope.bounds(&declared.bounds);
                let has = me.iter().flat_map(|own| above.iter().map(move |each| [*own, *each])).collect();
                let signatures = scope.named(item.id, &declared.generics).within(&declared.items).signatures(&me);
                Stated { signatures, has, ..Stated::default() }
            }
            ItemEnum::Struct(Struct { generics, .. }) | ItemEnum::Enum(Enum { generics, .. }) => {
                let parts = scope.named(item.id, generics).parts(item);
                let holds = scope.path(item.id).into_iter().flat_map(|own| parts.iter().map(move |part| [own, *part]));
                Stated { holds: holds.collect(), ..Stated::default() }
            }
            ItemEnum::Impl(written) if !written.is_synthetic && written.blanket_impl.is_none() => {
                let inside = scope.written(written).within(&written.items);
                let bearer = inside.owners(&written.for_);
                let worn = written.trait_.as_ref().and_then(|path| scope.path(path.id));
                let has = bearer.iter().filter_map(|own| worn.map(|each| [*own, each])).collect();
                let borne = inside.borne(item, written);
                Stated { signatures: inside.signatures(&bearer), has, borne, ..Stated::default() }
            }
            _ => Stated::default(),
        }
    }
}
