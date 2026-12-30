use newtype_derive::{Arbitrary, Newtype, Serialize};

pipeline::measured! {
    #[derive(Newtype, Serialize, Arbitrary,Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    #[must_use = "a write receipt says how many rows the store changed; use it or do not ask for it"]
    pub struct Written(usize);
}
