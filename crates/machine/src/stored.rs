use store_ports::Query;
use timer_ports::Wall;

use crate::asked::{Answered, Asked, Refusal, Request};
use crate::statement::{Capture, Commit, Replay};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fetch<Q>(Q);

impl<Q> Fetch<Q> {
    #[must_use]
    pub fn new(query: Q) -> Fetch<Q> {
        Fetch(query)
    }
}

impl<Q: Query + Clone> Request for Fetch<Q> {
    type Answer = Result<Q::Rows, Refusal>;

    fn asked(&self, _: Wall) -> Asked {
        let mut capture = Capture::default();
        let _captured = self.0.clone().rows(&mut capture);
        Asked::Fetched(capture.first())
    }

    fn heard(&self, answered: &Answered, _: Wall) -> Result<Q::Rows, Refusal> {
        let Answered::Rows(rows) = answered else { return Err(answered.refused()) };
        self.0.clone().rows(&mut Replay::new(rows.clone()?)).map_err(Refusal::said)
    }
}

impl Request for Commit {
    type Answer = Result<store_ports::Written, Refusal>;

    fn asked(&self, _: Wall) -> Asked {
        Asked::Committed(self.statements().to_vec())
    }

    fn heard(&self, answered: &Answered, _: Wall) -> Result<store_ports::Written, Refusal> {
        let Answered::Committed(written) = answered else { return Err(answered.refused()) };
        written.clone()
    }
}
