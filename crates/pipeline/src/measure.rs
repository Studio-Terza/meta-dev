use std::collections::{BTreeMap, BTreeSet};
use std::mem;
use std::time::Duration;

pub trait Measure: Default {
    #[must_use]
    fn joined(self, other: Self) -> Self;

    #[must_use]
    fn total(all: impl IntoIterator<Item = Self>) -> Self {
        Measure::halved(all.into_iter().collect())
    }

    #[must_use]
    fn halved(mut held: Vec<Self>) -> Self
    where
        Self: Sized,
    {
        match held.len() {
            0 => Self::default(),
            1 => held.pop().unwrap_or_default(),
            many => {
                let later = held.split_off(many / 2);
                Measure::halved(held).joined(Measure::halved(later))
            }
        }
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
