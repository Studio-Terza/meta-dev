use file_ports::{Bytes, Size, Text};
use transcript_ports::{Instant, Read, Stop};

#[derive(Debug)]
pub struct Log(Read);

impl Log {
    const INJECTED: &'static str = "Earlier owner words bearing on this:\n";
    const EVERY: usize = 20;
    const OFFSET: usize = 1;

    pub fn read(log: &Text) -> Log {
        Log(Read::complete(&Bytes::from(log), Size::default()))
    }

    pub fn held_out(self, after: &Instant) -> Vec<Stop> {
        let stops = self.0.stops().into_iter().filter_map(|stop| stop.fed_with(Log::INJECTED));
        let placed = stops.filter(|stop| stop.later_than(after).is_some());
        let chosen = placed.enumerate().filter(|(index, _stop)| index.checked_rem(Log::EVERY) == Some(Log::OFFSET));
        chosen.map(|(_index, stop)| stop).collect()
    }
}
