use newtype_derive::{Arbitrary, Deserialize, Newtype, Serialize};

pipeline::measured! {
    #[derive(Newtype, Serialize, Deserialize, Arbitrary, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    #[must_use = "a write receipt says how many rows the store changed; use it or do not ask for it"]
    pub struct Written(usize);
}
