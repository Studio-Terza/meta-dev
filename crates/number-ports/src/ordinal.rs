use std::iter;
use std::num::NonZeroU64;
use std::str::FromStr;

use newtype::Wrapping;
use newtype_derive::{Arbitrary, Deserialize, Display, Newtype, Serialize};

use crate::{Count, Unnumbered};

#[derive(
    Newtype, Arbitrary, Display, Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash,
)]
pub struct Ordinal(NonZeroU64);

impl Ordinal {
    pub fn every() -> impl Iterator<Item = Ordinal> {
        iter::successors(Some(Ordinal::default()), |last| Some(last.next()))
    }

    pub fn earlier(self) -> impl Iterator<Item = Ordinal> {
        Ordinal::every().take_while(move |before| *before < self)
    }

    #[must_use]
    pub fn past(earlier: Count) -> Ordinal {
        match u64::try_from(earlier.taken()) {
            Ok(counted) => Ordinal(NonZeroU64::MIN.saturating_add(counted)),
            Err(_beyond) => Ordinal(NonZeroU64::MAX),
        }
    }

    #[must_use]
    pub fn next(self) -> Ordinal {
        Ordinal(self.0.saturating_add(1))
    }
}

impl Default for Ordinal {
    fn default() -> Ordinal {
        Ordinal(NonZeroU64::MIN)
    }
}

impl From<Ordinal> for Count {
    fn from(last: Ordinal) -> Count {
        match usize::try_from(last.0.get()) {
            Ok(counted) => Count::new(counted),
            Err(_beyond) => Count::new(usize::MAX),
        }
    }
}

impl From<Ordinal> for i64 {
    fn from(last: Ordinal) -> i64 {
        i64::from(Count::from(last))
    }
}

impl TryFrom<Count> for Ordinal {
    type Error = Unnumbered;

    fn try_from(counted: Count) -> Result<Ordinal, Unnumbered> {
        u64::try_from(counted.taken()).and_then(NonZeroU64::try_from).map(Ordinal).map_err(|_unfit| Unnumbered)
    }
}

impl FromStr for Ordinal {
    type Err = Unnumbered;

    fn from_str(digits: &str) -> Result<Ordinal, Unnumbered> {
        digits.parse().map(Ordinal).map_err(|_unread| Unnumbered)
    }
}
