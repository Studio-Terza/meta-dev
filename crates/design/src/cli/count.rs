use newtype::{Arbitrary, Display, Newtype, Serialize};

pipeline::measured! {
    #[derive(Newtype, Arbitrary, Display, Serialize, Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Count(usize);
}
