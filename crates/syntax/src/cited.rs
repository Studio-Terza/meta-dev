use file_ports::Location;
use json_derive::Ours;
use newtype_derive::{Deserialize, Display, Newtype, Serialize};
use proc_macro2::Ident;

use crate::failure::Failure;
use crate::tree::{Site, Tree};

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Named(String);

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Behaviour(String);

#[derive(Debug, serde::Deserialize, serde::Serialize, Ours)]
#[serde(deny_unknown_fields)]
pub(crate) struct Cited {
    path: Location,
    item: Named,
}

impl Cited {
    pub(crate) fn unplaced(&self, tree: &Tree, site: &Site) -> Option<Failure> {
        let real = site.placed(&self.path);
        let unplaced = || Failure::Unplaced { path: site.shown(&real), item: self.item.clone() };
        self.item.placed(tree, &real).any().is_none().then(unplaced)
    }
}

impl PartialEq<Ident> for Named {
    fn eq(&self, ident: &Ident) -> bool {
        *ident == self.0
    }
}
