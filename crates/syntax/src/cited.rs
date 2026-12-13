use file_ports::Location;
use json_derive::Ours;
use newtype_derive::{Deserialize, Display, Newtype, Serialize};

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Named(String);

#[derive(Newtype, Deserialize, Serialize, Clone, Debug, PartialEq, Eq)]
pub(crate) struct Placed(Location);

#[derive(Newtype, Deserialize, Serialize, Display, Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Behaviour(String);

#[derive(Debug, serde::Deserialize, serde::Serialize, Ours)]
#[serde(deny_unknown_fields)]
pub(crate) struct Cited {
    path: Placed,
    item: Named,
}

impl Named {
    pub(crate) fn read(&self) -> &str {
        &self.0
    }
}

impl Placed {
    pub(crate) fn under(&self, root: &Location) -> Location {
        root.join(self.0.as_os_str())
    }
}

impl Cited {
    pub(crate) fn path(&self) -> &Placed {
        &self.path
    }

    pub(crate) fn item(&self) -> &Named {
        &self.item
    }
}
