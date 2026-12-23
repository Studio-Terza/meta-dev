use newtype_derive::{Arbitrary, Measure, Newtype};
use number_ports::Count;

#[derive(Newtype, Measure, Arbitrary, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[must_use = "a write receipt says how many rows the store changed; use it or do not ask for it"]
pub struct Written(Count);

impl Written {
    pub fn counted<Held>(self, built: impl FnOnce(Count) -> Held) -> Held {
        built(self.0)
    }
}
