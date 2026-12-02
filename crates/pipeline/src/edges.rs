use std::collections::{BTreeMap, BTreeSet};
use std::iter;

use crate::Measure;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edges<From: Ord, To: Ord>(BTreeMap<From, BTreeSet<To>>);

impl<From: Ord, To: Ord> Default for Edges<From, To> {
    fn default() -> Edges<From, To> {
        Edges(BTreeMap::new())
    }
}

impl<From: Ord, To: Ord> Measure for Edges<From, To> {
    fn joined(self, other: Edges<From, To>) -> Edges<From, To> {
        Edges(self.0.joined(other.0))
    }
}

impl<From: Ord, To: Ord> Edges<From, To> {
    #[must_use]
    pub fn node(from: From) -> Edges<From, To> {
        Edges(BTreeMap::from([(from, BTreeSet::new())]))
    }

    #[must_use]
    pub fn edge(from: From, to: To) -> Edges<From, To> {
        Edges(BTreeMap::from([(from, BTreeSet::from([to]))]))
    }

    pub fn targets(&self, from: &From) -> Option<&BTreeSet<To>> {
        self.0.get(from)
    }

    pub fn nodes(&self) -> impl Iterator<Item = &From> {
        self.0.keys()
    }

    #[must_use]
    pub fn reached(&self) -> BTreeSet<&To> {
        self.0.values().flatten().collect()
    }

    #[must_use]
    pub fn crowded(self) -> Edges<From, To> {
        Edges(self.0.into_iter().filter(|(_, targets)| targets.len() > 1).collect())
    }
}

impl<Node: Ord> Edges<Node, Node> {
    #[must_use]
    pub fn ancestors<'tree>(&'tree self, node: &'tree Node) -> Vec<&'tree Node> {
        let parent = |child: &'tree Node| self.0.get(child).and_then(BTreeSet::first);
        iter::successors(parent(node), |above| parent(above)).take(self.0.len()).collect()
    }

    pub fn reachable<'graph>(&'graph self, starts: impl IntoIterator<Item = &'graph Node>) -> BTreeSet<&'graph Node> {
        let first: BTreeSet<&Node> = starts.into_iter().collect();
        let grown = iter::successors(Some(first), |known| {
            let next: BTreeSet<&Node> = known.iter().flat_map(|node| self.0.get(*node).into_iter().flatten()).collect();
            let fresh: BTreeSet<&Node> = next.difference(known).copied().collect();
            fresh.first().map(|_| known.union(&fresh).copied().collect())
        });
        grown.last().unwrap_or_default()
    }
}

impl<From: Ord + Clone, To: Ord + Clone> Edges<From, To> {
    #[must_use]
    pub fn neighbourhoods(&self) -> Edges<BTreeSet<To>, From> {
        Edges::total(self.0.iter().map(|(from, targets)| Edges::edge(targets.clone(), from.clone())))
    }
}
