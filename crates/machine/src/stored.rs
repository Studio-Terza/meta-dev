use store_ports::Query;
use timer_ports::Wall;

use crate::asked::{Answered, Asked, Refusal, Request};
use crate::statement::{Capture, Replay};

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

    fn asked(&self, _: Wall) -> Vec<Asked> {
        let mut capture = Capture::default();
        let _captured = self.0.clone().rows(&mut capture);
        capture.asked()
    }

    fn heard(&self, answered: &[Answered], _: Wall) -> Result<Q::Rows, Refusal> {
        self.0.clone().rows(&mut Replay::of(answered)?).map_err(Refusal::from)
    }
}
