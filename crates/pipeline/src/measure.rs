use std::collections::{BTreeMap, BTreeSet};
use std::{iter, mem};

use crate::walk::{Frontier, Walk, Walked};

pub trait Measure: Default {
    #[must_use]
    fn joined(self, other: Self) -> Self;

    #[must_use]
    fn total(all: impl IntoIterator<Item = Self>) -> Self {
        Walk::walked(Pairing(all.into_iter().collect()))
    }

    fn joining(&mut self, other: Self) {
        *self = mem::take(self).joined(other);
    }
}

#[derive(Debug)]
struct Pairing<Held>(Vec<Held>);

impl<Held: Measure> Frontier for Pairing<Held> {
    type Reached = Held;

    fn stepped(self) -> Walked<Pairing<Held>, Held> {
        let mut held = self.0.into_iter();
        match (held.next(), held.next()) {
            (None, _) => Walked::Reached(Held::default()),
            (Some(only), None) => Walked::Reached(only),
            (Some(first), Some(second)) => {
                let later = iter::once(()).cycle().map_while(|()| {
                    let one = held.next()?;
                    Some(match held.next() {
                        Some(two) => one.joined(two),
                        None => one,
                    })
                });
                Walked::Going(Pairing(iter::once(first.joined(second)).chain(later).collect()))
            }
        }
    }
}

impl Measure for () {
    fn joined(self, (): ()) {}
}

impl<Held> Measure for Option<Held> {
    fn joined(self, other: Option<Held>) -> Option<Held> {
        other.or(self)
    }
}

impl<Item> Measure for Vec<Item> {
    fn joined(self, other: Vec<Item>) -> Vec<Item> {
        if other.is_empty() {
            self
        } else if self.is_empty() {
            other
        } else {
            self.into_iter().chain(other).collect()
        }
    }

    fn total(all: impl IntoIterator<Item = Vec<Item>>) -> Vec<Item> {
        all.into_iter().flatten().collect()
    }
}

impl<Item: Ord> Measure for BTreeSet<Item> {
    fn joined(self, other: BTreeSet<Item>) -> BTreeSet<Item> {
        if other.is_empty() {
            self
        } else if self.is_empty() {
            other
        } else {
            other.into_iter().chain(self).collect()
        }
    }

    fn total(all: impl IntoIterator<Item = BTreeSet<Item>>) -> BTreeSet<Item> {
        let mut held: Vec<BTreeSet<Item>> = all.into_iter().collect();
        held.reverse();
        held.into_iter().flatten().collect()
    }
}

impl<Key: Ord, Value: Measure> Measure for BTreeMap<Key, Value> {
    fn joined(mut self, other: BTreeMap<Key, Value>) -> BTreeMap<Key, Value> {
        let joined: Vec<(Key, Value)> = other
            .into_iter()
            .map(|(key, measure)| {
                let earlier = self.remove(&key).unwrap_or_default();
                (key, earlier.joined(measure))
            })
            .collect();
        match joined.first() {
            None => self,
            Some(_joined) => self.into_iter().chain(joined).collect(),
        }
    }

    fn total(all: impl IntoIterator<Item = BTreeMap<Key, Value>>) -> BTreeMap<Key, Value> {
        let mut held: Vec<(Key, Value)> = all.into_iter().flatten().collect();
        held.sort_by(|one, two| one.0.cmp(&two.0));
        let runs: Vec<usize> = held.chunk_by(|one, two| one.0 == two.0).map(<[(Key, Value)]>::len).collect();
        let grouped = runs.into_iter().scan(held.into_iter(), |pairs, run| {
            let mut group: Vec<(Key, Value)> = pairs.take(run).collect();
            let (key, last) = group.pop()?;
            let earlier: Value = Measure::total(group.into_iter().map(|pair| pair.1));
            Some((key, earlier.joined(last)))
        });
        grouped.collect()
    }
}
