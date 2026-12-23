use crate::kind::Lost;
use crate::{Kind, Skipped, Uuid};

#[derive(serde::Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Unrecognised {
    #[serde(rename = "type", alias = "kind")]
    kind: Kind,
    uuid: Option<Uuid>,
    #[serde(rename = "parentUuid")]
    parent: Option<Uuid>,
}

impl From<Lost> for Unrecognised {
    fn from(lost: Lost) -> Unrecognised {
        Unrecognised { kind: Kind::from(lost), uuid: None, parent: None }
    }
}

impl Unrecognised {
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
