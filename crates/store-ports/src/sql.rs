use newtype_derive::{Display, Newtype};

#[derive(Newtype, Display, derive_more::Into, Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sql(&'static str);
