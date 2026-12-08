use std::collections::{BTreeMap, BTreeSet};
use std::mem;
use std::time::Duration;

pub trait Measure: Default {
    #[must_use]
    fn joined(self, other: Self) -> Self;

    #[must_use]
    fn total(all: impl IntoIterator<Item = Self>) -> Self {
        all.into_iter().reduce(Self::joined).unwrap_or_default()
    }

    fn joining(&mut self, other: Self) {
        *self = mem::take(self).joined(other);
    }
}

impl Measure for usize {
    fn joined(self, other: usize) -> usize {
        self.saturating_add(other)
    }
}

impl Measure for i64 {
    fn joined(self, other: i64) -> i64 {
        self.saturating_add(other)
    }
}

impl Measure for u64 {
    fn joined(self, other: u64) -> u64 {
        self.saturating_add(other)
    }
}

impl Measure for Duration {
    fn joined(self, other: Duration) -> Duration {
        self.saturating_add(other)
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
        match (self.is_empty(), other.is_empty()) {
            (_, true) => self,
            (true, false) => other,
            (false, false) => self.into_iter().chain(other).collect(),
        }
    }

    fn total(all: impl IntoIterator<Item = Vec<Item>>) -> Vec<Item> {
        all.into_iter().flatten().collect()
    }
}

impl<Item: Ord> Measure for BTreeSet<Item> {
    fn joined(self, other: BTreeSet<Item>) -> BTreeSet<Item> {
        match (self.is_empty(), other.is_empty()) {
            (_, true) => self,
            (true, false) => other,
            (false, false) => other.into_iter().chain(self).collect(),
        }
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
        let mut pairs: Vec<(Key, Value)> = all.into_iter().flatten().collect();
        pairs.sort_by(|(earlier, _), (later, _)| earlier.cmp(later));
        pairs.dedup_by(|(later, after), (earlier, before)| {
            let same = later == earlier;
            let joined = same.then(|| mem::take(before).joined(mem::take(after)));
            joined.is_some_and(|measure| {
                *before = measure;
                true
            })
        });
        pairs.into_iter().collect()
    }
}
