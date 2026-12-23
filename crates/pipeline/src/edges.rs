use std::collections::{BTreeMap, BTreeSet};
use std::iter;

use crate::{Frontier, Measure, Walk, Walked};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Edges<From: Ord, To: Ord>(BTreeMap<From, BTreeSet<To>>);

#[derive(Debug)]
struct Reaching<'graph, Node: Ord> {
    edges: &'graph Edges<Node, Node>,
    known: BTreeSet<&'graph Node>,
    fresh: BTreeSet<&'graph Node>,
}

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
        Edges(self.0.into_iter().filter(|(_, targets)| targets.first() != targets.last()).collect())
    }
}

impl<Node: Ord> Edges<Node, Node> {
    #[must_use]
    pub fn ancestors<'tree>(&'tree self, node: &'tree Node) -> Vec<&'tree Node> {
        let parent = |child: &'tree Node| self.0.get(child).and_then(BTreeSet::first);
        iter::successors(parent(node), |above| parent(above)).take(self.0.len()).collect()
    }

    pub fn reachable<'graph>(&'graph self, starts: impl IntoIterator<Item = &'graph Node>) -> BTreeSet<&'graph Node> {
        Walk::walked(Reaching { edges: self, known: BTreeSet::new(), fresh: starts.into_iter().collect() })
    }
}

impl<'graph, Node: Ord> Frontier for Reaching<'graph, Node> {
    type Reached = BTreeSet<&'graph Node>;

    fn stepped(self) -> Walked<Reaching<'graph, Node>, BTreeSet<&'graph Node>> {
        let Reaching { edges, known, fresh } = self;
        if fresh.is_empty() {
            Walked::Reached(known)
        } else {
            let beyond: BTreeSet<&Node> = fresh.iter().filter_map(|node| edges.0.get(*node)).flatten().collect();
            let reached = known.joined(fresh);
            let onward = beyond.difference(&reached).copied().collect();
            Walked::Going(Reaching { edges, known: reached, fresh: onward })
        }
    }
}

impl<From: Ord + Clone, To: Ord + Clone> Edges<From, To> {
    #[must_use]
    pub fn neighbourhoods(&self) -> Edges<BTreeSet<To>, From> {
        Edges::total(self.0.iter().map(|(from, targets)| Edges::edge(targets.clone(), from.clone())))
    }
}
