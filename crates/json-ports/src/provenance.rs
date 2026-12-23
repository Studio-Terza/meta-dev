use std::collections::{BTreeMap, BTreeSet};

use file_ports::{Location, Text};

pub trait Provenance {
    type Origin;
}

#[derive(Debug)]
pub enum Ours {}

#[derive(Debug)]
pub enum Foreign {}

impl Provenance for Text {
    type Origin = Ours;
}

impl Provenance for Location {
    type Origin = Ours;
}

impl<Borrowed: Provenance + ?Sized> Provenance for &Borrowed {
    type Origin = Borrowed::Origin;
}

impl<Item: Provenance<Origin = Ours>> Provenance for [Item] {
    type Origin = Ours;
}

impl<Item: Provenance<Origin = Ours>, const LENGTH: usize> Provenance for [Item; LENGTH] {
    type Origin = Ours;
}

impl<Item: Provenance<Origin = Ours>> Provenance for Vec<Item> {
    type Origin = Ours;
}

impl<Item: Provenance<Origin = Ours>> Provenance for Option<Item> {
    type Origin = Ours;
}

impl<Item: Provenance<Origin = Ours>> Provenance for BTreeSet<Item> {
    type Origin = Ours;
}

impl<Key: Provenance<Origin = Ours>, Item: Provenance<Origin = Ours>> Provenance for BTreeMap<Key, Item> {
    type Origin = Ours;
}
