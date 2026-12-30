mod boundary;

use std::fmt;

use crate::{Kind, Uuid};

#[derive(json_derive::Foreign, serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Unrecognised {
    #[serde(rename = "type", alias = "kind")]
    kind: Kind,
    uuid: Option<Uuid>,
    #[serde(rename = "parentUuid")]
    parent: Option<Uuid>,
}

impl Unrecognised {
    const UNREADABLE: &'static str = "unreadable";

    pub(crate) fn within(self, uuid: Uuid, parent: Option<Uuid>) -> Unrecognised {
        Unrecognised { kind: self.kind, uuid: Some(uuid), parent }
    }
}

impl fmt::Display for Unrecognised {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.kind.fmt(formatter)
    }
}
