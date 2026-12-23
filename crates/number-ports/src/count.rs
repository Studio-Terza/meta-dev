use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::str::FromStr;

use newtype_derive::{Arbitrary, Deserialize, Display, Measure, Newtype, Serialize};
use pipeline::Measure;

use crate::Unnumbered;

#[derive(
    Newtype,
    Arbitrary,
    Display,
    Measure,
    Serialize,
    Deserialize,
    Clone,
    Copy,
    Debug,
    Default,
    PartialEq,
    Eq,
    PartialOrd,
    Ord,
    Hash,
)]
#[measure(saturating)]
pub struct Count(usize);

impl Count {
    #[must_use]
    pub fn of(held: impl IntoIterator) -> Count {
        Count(held.into_iter().count())
    }

    pub fn grouped<Key: Ord>(keys: impl IntoIterator<Item = Key>) -> BTreeMap<Key, Count> {
        Measure::total(keys.into_iter().map(|key| BTreeMap::from([(key, Count(1))])))
    }

    #[must_use]
    pub fn shared(whole: Count, among: Count) -> Count {
        Count(whole.0.div_ceil(among.0.max(1)))
    }

    #[must_use]
    pub fn beyond(self, earlier: impl Iterator<Item = Count>) -> Count {
        Count(self.0.saturating_sub(earlier.max().unwrap_or_default().0))
    }

    #[must_use]
    pub fn half(whole: Count) -> Count {
        Count(whole.0.div_ceil(2))
    }

    #[must_use]
    pub fn capped(held: u128) -> Count {
        Count(usize::try_from(held).into_iter().next().unwrap_or(usize::MAX))
    }

    pub fn chunked<Held: Clone>(self, whole: &[Held]) -> Vec<Vec<Held>> {
        let size = NonZeroUsize::new(self.0).unwrap_or(NonZeroUsize::MIN);
        whole.chunks(size.get()).map(<[Held]>::to_vec).collect()
    }

    pub fn each(self) -> impl Iterator<Item = Count> {
        (Count::default().0..self.0).map(Count)
    }

    pub fn held<Held>(self, among: &[Held]) -> Option<&Held> {
        among.get(self.0)
    }
}

impl From<Count> for i64 {
    fn from(counted: Count) -> i64 {
        i64::try_from(counted.0).into_iter().next().unwrap_or(i64::MAX)
    }
}

impl FromStr for Count {
    type Err = Unnumbered;

    fn from_str(digits: &str) -> Result<Count, Unnumbered> {
        digits.parse().map(Count).map_err(|_unread| Unnumbered)
    }
}
