use std::{iter, mem};

use crate::measure::Measure;
use crate::walk::{Frontier, Walk, Walked};

#[derive(Debug)]
struct Carrying<Item> {
    passed: Vec<Option<Vec<Item>>>,
    ahead: Vec<Option<Vec<Item>>>,
    carried: Vec<Item>,
}

#[derive(Debug)]
pub struct Gathered<Item>(Vec<Option<Vec<Item>>>);

impl<Item> Carrying<Item> {
    fn of(chunks: Vec<Option<Vec<Item>>>, carried: Vec<Item>) -> Carrying<Item> {
        Carrying { passed: Vec::new(), ahead: chunks, carried }
    }

    fn settled(self) -> Vec<Option<Vec<Item>>> {
        let Carrying { passed, ahead, carried } = self;
        let onward = ahead.into_iter().skip(1);
        passed.into_iter().chain([Some(carried)]).chain(onward).collect()
    }
}

impl<Item> Frontier for Carrying<Item> {
    type Reached = Vec<Option<Vec<Item>>>;

    fn stepped(self) -> Walked<Carrying<Item>, Vec<Option<Vec<Item>>>> {
        let Carrying { passed, mut ahead, carried } = self;
        match ahead.first_mut().and_then(Option::take) {
            Some(older) => {
                let joined = older.into_iter().chain(carried).collect();
                let gone = passed.into_iter().chain([None]).collect();
                let onward = ahead.into_iter().skip(1).collect();
                Walked::Going(Carrying { passed: gone, ahead: onward, carried: joined })
            }
            None => Walked::Reached(Carrying { passed, ahead, carried }.settled()),
        }
    }
}

impl<Item> Default for Gathered<Item> {
    fn default() -> Gathered<Item> {
        Gathered(Vec::new())
    }
}

impl<Item> Gathered<Item> {
    pub fn iter(&self) -> impl Iterator<Item = &Item> {
        self.0.iter().rev().flatten().flatten()
    }

    pub fn gathering(&mut self, chunk: Vec<Item>) {
        let held = (!chunk.is_empty()).then_some(chunk);
        held.map_or_default(|gathered| {
            self.0 = Walk::walked(Carrying::of(mem::take(&mut self.0), gathered));
        });
    }
}

impl<Item> Measure for Gathered<Item> {
    fn joined(self, other: Gathered<Item>) -> Gathered<Item> {
        let mut held = self;
        let later = other.0.into_iter().rev().flatten();
        let gathered = later.map(|chunk| held.gathering(chunk));
        let _settled: usize = gathered.count();
        held
    }
}

impl<Item> FromIterator<Item> for Gathered<Item> {
    fn from_iter<Items: IntoIterator<Item = Item>>(items: Items) -> Gathered<Item> {
        let mut held = Gathered::default();
        held.gathering(items.into_iter().collect());
        held
    }
}

impl<Item> IntoIterator for Gathered<Item> {
    type Item = Item;

    type IntoIter = iter::Flatten<iter::Flatten<iter::Rev<std::vec::IntoIter<Option<Vec<Item>>>>>>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter().rev().flatten().flatten()
    }
}
