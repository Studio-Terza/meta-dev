use newtype_derive::{Arbitrary, Measure, Newtype};

#[derive(Newtype, Measure, Arbitrary, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[must_use = "a write receipt says how many rows the store changed; use it or do not ask for it"]
pub struct Written(usize);

impl Written {
    pub fn counted<Held>(self, built: impl FnOnce(usize) -> Held) -> Held {
        built(self.0)
    }
}
