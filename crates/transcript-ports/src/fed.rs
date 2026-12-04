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

    #[must_use]
    pub fn placed(&self) -> &Skipped {
        &self.placed
    }

    #[must_use]
    pub fn at(&self) -> &Instant {
        &self.at
    }

    #[must_use]
    pub fn text(&self) -> &Body {
        &self.text
    }
}
