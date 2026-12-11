use crate::{Body, Instant, Skipped};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fed {
    placed: Skipped,
    at: Instant,
    text: Body,
}

impl Fed {
    pub(crate) fn new(placed: Skipped, at: Instant, text: Body) -> Fed {
        Fed { placed, at, text }
    }

    pub fn made<'held, Held>(
        &'held self,
        built: impl FnOnce(&'held Skipped, &'held Instant, &'held Body) -> Held,
    ) -> Held {
        built(&self.placed, &self.at, &self.text)
    }
}
