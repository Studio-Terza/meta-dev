use newtype_derive::{Deserialize, Display, Newtype, Serialize};
use proc_macro2::Ident;

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Named(String);

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Behaviour(String);

impl Named {
    pub(crate) fn names(&self, ident: &Ident) -> Option<&Named> {
        (*ident == self.0).then_some(self)
    }
}
