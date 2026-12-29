use newtype_derive::{Display, Newtype};

pipeline::measured! {
    #[derive(Newtype, Display, Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Calls(usize);
}
