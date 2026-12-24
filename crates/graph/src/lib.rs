mod scope;

use std::collections::{BTreeMap, BTreeSet};

use petgraph::algo::tarjan_scc;
use petgraph::graphmap::DiGraphMap;
use rustdoc_types::{Crate, Item, ItemEnum, ItemKind};

use scope::{Scope, Signature};

#[derive(Debug)]
pub struct Graph<'doc> {
    nodes: BTreeMap<&'doc [String], ItemKind>,
    signatures: Vec<Signature<'doc>>,
    has: BTreeSet<[&'doc [String]; 2]>,
}

#[derive(Debug, Default)]
struct Stated<'doc> {
    signatures: Vec<Signature<'doc>>,
    has: Vec<[&'doc [String]; 2]>,
}

impl<'doc> Graph<'doc> {
    const SHOWN: usize = 6;

    #[must_use]
    pub fn of(docs: &'doc [Crate]) -> Graph<'doc> {
        let items = || docs.iter().flat_map(|doc| doc.index.values().map(move |item| (Scope::of(doc), item)));
        let kinds = [ItemKind::Struct, ItemKind::Enum, ItemKind::Trait];
        let kinded = items().filter(|(_, item)| kinds.contains(&item.inner.item_kind()));
        let nodes = kinded.filter_map(|(scope, item)| Some((scope.path(item.id)?, item.inner.item_kind()))).collect();
        let stated: Vec<Stated<'_>> = items().map(|(scope, item)| Stated::of(&scope, item)).collect();
        let has = stated.iter().flat_map(|each| each.has.iter().copied()).collect();
        let mut signatures: Vec<Signature<'_>> = stated.into_iter().flat_map(|each| each.signatures).collect();
        signatures.sort_unstable();
        Graph { nodes, signatures, has }
    }

    fn arrows(&self) -> DiGraphMap<&[String], &str> {
        let ours = |name: &&&[String]| self.nodes.contains_key(**name);
        let joined = self.signatures.iter().flat_map(|signature| {
            let from = signature.from.iter().filter(ours);
            from.flat_map(move |a| signature.output.iter().filter(ours).map(move |b| (*a, *b, signature.name)))
        });
        joined.filter(|(a, b, _)| a != b).collect()
    }

    #[must_use]
    pub fn shown(&self, who: Option<&str>) -> String {
        let arrows = self.arrows();
        let traits = self.nodes.values().filter(|kind| **kind == ItemKind::Trait).count();
        let unborne = self.signatures.iter().filter(|signature| signature.owners.is_empty()).count();
        let cycle = Graph::largest(&arrows);
        let without: BTreeSet<_> = cycle
            .iter()
            .map(|node| {
                let mut rest = arrows.clone();
                rest.remove_node(node);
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
        let held =
            without.iter().take(Graph::SHOWN).map(|(left, name)| format!("  {left} without {}\n", name.join("::")));
        let asked = |name: &[String]| who.is_some_and(|last| name.last().is_some_and(|own| own == last));
        let leaving = arrows.all_edges().filter(|(a, _, _)| asked(a));
        let left = leaving.map(|(a, b, by)| format!("{} --{by}--> {}\n", a.join("::"), b.join("::")));
        let worn =
            self.has.iter().filter(|[a, _]| asked(a)).map(|[a, b]| format!("{} has {}\n", a.join("::"), b.join("::")));
        counted.into_iter().chain(held).chain(left).chain(worn).collect()
    }

    fn largest<'arrows>(arrows: &DiGraphMap<&'arrows [String], &'arrows str>) -> Vec<&'arrows [String]> {
        tarjan_scc(arrows).into_iter().max_by_key(Vec::len).unwrap_or_default()
    }
}

impl<'doc> Stated<'doc> {
    fn of(scope: &Scope<'doc>, item: &'doc Item) -> Stated<'doc> {
        match &item.inner {
            ItemEnum::Trait(declared) => {
                let me: BTreeSet<_> = scope.path(item.id).into_iter().collect();
                let above = scope.bounds(&declared.bounds, 0);
                let has = me.iter().flat_map(|own| above.iter().map(move |each| [*own, *each])).collect();
                Stated {
                    signatures: scope.within(&declared.items, &declared.generics, me.clone()).signatures(&me),
                    has,
                }
            }
            ItemEnum::Impl(written) if !written.is_synthetic && written.blanket_impl.is_none() => {
                let me = scope.within(&written.items, &written.generics, BTreeSet::new()).names(&written.for_, 0);
                let bearer = scope.bearer(&written.for_).map_or_else(|| me.clone(), |own| BTreeSet::from([own]));
                let worn = written.trait_.as_ref().and_then(|path| scope.path(path.id));
                let has = bearer.iter().filter_map(|own| worn.map(|each| [*own, each])).collect();
                Stated { signatures: scope.within(&written.items, &written.generics, me).signatures(&bearer), has }
            }
            _ => Stated::default(),
        }
    }
}
