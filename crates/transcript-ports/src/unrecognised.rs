mod boundary;

use crate::{Kind, Skipped, Uuid};

#[derive(serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Unrecognised {
    #[serde(rename = "type", alias = "kind")]
    kind: Kind,
    uuid: Option<Uuid>,
    #[serde(rename = "parentUuid")]
    parent: Option<Uuid>,
}

impl Unrecognised {
    const UNREADABLE: &'static str = "unreadable";

    pub fn made<'held, Held>(&'held self, built: impl FnOnce(&'held Kind) -> Held) -> Held {
        built(&self.kind)
    }

    #[must_use]
    pub fn passing(&self) -> Option<Skipped> {
        self.uuid.clone().map(|uuid| Skipped::new(uuid, self.parent.clone()))
    }

    pub(crate) fn within(self, uuid: Uuid, parent: Option<Uuid>) -> Unrecognised {
        Unrecognised { kind: self.kind, uuid: Some(uuid), parent }
    }
}
