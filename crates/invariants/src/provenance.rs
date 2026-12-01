use std::collections::BTreeMap;
use std::num::{NonZeroU32, NonZeroU64};
use std::path::{Path, PathBuf};

pub trait Provenance {
    type Origin;
}

#[derive(Debug)]
pub enum Ours {}

#[derive(Debug)]
pub enum Foreign {}

macro_rules! ours {
    ($($written:ty),+ $(,)?) => {
        $(impl Provenance for $written {
            type Origin = Ours;
        })+
    };
}

ours!(str, String, bool, u8, u16, u32, u64, usize, i32, i64, NonZeroU32, NonZeroU64, Path, PathBuf);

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

impl<Key: Provenance<Origin = Ours>, Item: Provenance<Origin = Ours>> Provenance for BTreeMap<Key, Item> {
    type Origin = Ours;
}
