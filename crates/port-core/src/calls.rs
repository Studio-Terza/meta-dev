use newtype_derive::{Arbitrary, Display, Measure, Newtype};

#[derive(Newtype, Measure, Arbitrary, Display, Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Calls(usize);
