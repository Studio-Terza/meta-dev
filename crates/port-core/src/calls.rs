use newtype_derive::{Arbitrary, Display, Newtype};

pipeline::measured! {
    #[derive(Newtype, Arbitrary, Display, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
    pub struct Calls(usize);
}
