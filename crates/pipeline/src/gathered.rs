use std::{iter, mem};

use crate::measure::Measure;
use crate::walk::{Frontier, Walk, Walked};

#[derive(Debug)]
struct Settling<Item>(Vec<Vec<Item>>);

impl<Item> Frontier for Settling<Item> {
    type Reached = Vec<Vec<Item>>;

    fn stepped(mut self) -> Walked<Self, Vec<Vec<Item>>> {
        let merging = match self.0.as_slice() {
            [.., earlier, later] => later.len() >= earlier.len(),
            [] | [_] => false,
        };
        if merging {
            let later = self.0.pop().unwrap_or_default();
            let earlier = self.0.pop().unwrap_or_default();
            let joined = earlier.into_iter().chain(later).collect();
            Walked::Going(Settling(self.0.into_iter().chain([joined]).collect()))
        } else {
            Walked::Reached(self.0)
        }
    }
}

#[derive(Debug)]
pub struct Gathered<Item>(Vec<Vec<Item>>);

impl<Item> Default for Gathered<Item> {
    fn default() -> Gathered<Item> {
        Gathered(Vec::new())
    }
}

impl<Item> Gathered<Item> {
    #[must_use]
    pub fn first(&self) -> Option<&Item> {
        self.0.iter().flatten().next()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Item> {
        self.0.iter().flatten()
    }

    pub fn gathering(&mut self, chunk: Vec<Item>) {
        let held = (!chunk.is_empty()).then_some(chunk);
        held.map_or_default(|gathered| {
            let chunks = mem::take(&mut self.0).into_iter().chain([gathered]).collect();
            self.0 = Gathered::settled(chunks);
        });
    }

    fn settled(chunks: Vec<Vec<Item>>) -> Vec<Vec<Item>> {
        Walk::walked(Settling(chunks))
    }
}

impl<Item> Measure for Gathered<Item> {
    fn joined(self, other: Gathered<Item>) -> Gathered<Item> {
        match (self.0.first(), other.0.first()) {
            (_, None) => self,
            (None, Some(_held)) => other,
            (Some(_held), Some(_more)) => Gathered(Gathered::settled(self.0.into_iter().chain(other.0).collect())),
        }
    }

    fn joining(&mut self, other: Gathered<Item>) {
        *self = mem::take(self).joined(other);
    }

    fn total(all: impl IntoIterator<Item = Gathered<Item>>) -> Gathered<Item> {
        Gathered(all.into_iter().flat_map(|held| held.0).collect())
    }
}

impl<Item> FromIterator<Item> for Gathered<Item> {
    fn from_iter<Items: IntoIterator<Item = Item>>(items: Items) -> Gathered<Item> {
        let chunk: Vec<Item> = items.into_iter().collect();
        let held = (!chunk.is_empty()).then_some(chunk);
        Gathered(Vec::from_iter(held))
    }
}

impl<Item> IntoIterator for Gathered<Item> {
    type Item = Item;

    type IntoIter = iter::Flatten<std::vec::IntoIter<Vec<Item>>>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter().flatten()
    }
}
