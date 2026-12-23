use newtype_derive::{Deserialize, Display, Newtype, Serialize};
use proc_macro2::Ident;

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Named(String);

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Behaviour(String);

impl PartialEq<Named> for Ident {
    fn eq(&self, other: &Named) -> bool {
        *self == other.0
    }
}
