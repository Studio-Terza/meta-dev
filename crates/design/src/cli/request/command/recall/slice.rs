use file_ports::{Bytes, Text};
use invariants::Ignoring;
use transcript_ports::{Cursor, Instant, Read, Stop};

use crate::cli::request::ignored::Ignored;

#[derive(Debug)]
pub struct Log(Option<Read>);

impl Log {
    const INJECTED: &'static str = "Earlier owner words bearing on this:\n";
    const EVERY: usize = 20;
    const OFFSET: usize = 1;

    pub fn read(log: &Text) -> Log {
        Log(Read::complete(&Bytes::from(log), Cursor::default()).ignoring(Ignored::Unlogged))
    }

    pub fn held_out(self, after: &Instant) -> Vec<Stop> {
        let stops = self.0.into_iter().flat_map(Read::stops).filter_map(|stop| stop.fed_with(Log::INJECTED));
        let placed = stops.filter(|stop| stop.later_than(after).is_some());
        let chosen = placed.enumerate().filter(|(index, _stop)| index.checked_rem(Log::EVERY) == Some(Log::OFFSET));
        chosen.map(|(_index, stop)| stop).collect()
    }
}
