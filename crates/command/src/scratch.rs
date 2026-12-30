use file_ports::Location;
use grammar::shell::Word;

use crate::refusal::Refusal;
use crate::spelled::Sink;

#[derive(Debug)]
pub struct Scratch(Location);

impl Scratch {
    #[must_use]
    pub fn new(folder: Location) -> Scratch {
        Scratch(folder)
    }

    pub(crate) fn outside(&self, written: &Word) -> Option<Refusal> {
        let below = written.place().filter(|place| place.normalized().under(&self.0).is_some());
        let kept = written.read::<Sink>().is_none() && below.is_none();
        kept.then(|| Refusal::Wrote { path: written.clone(), scratch: self.0.clone() })
    }
}
