use crate::Uuid;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Skipped {
    uuid: Uuid,
    parent: Option<Uuid>,
}

impl Skipped {
    #[must_use]
    pub fn new(uuid: Uuid, parent: Option<Uuid>) -> Skipped {
        Skipped { uuid, parent }
    }

    pub fn made<'held, Held>(&'held self, built: impl FnOnce(&'held Uuid, Option<&'held Uuid>) -> Held) -> Held {
        built(&self.uuid, self.parent.as_ref())
    }
}
