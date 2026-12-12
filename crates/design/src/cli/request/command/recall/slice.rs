use std::collections::BTreeSet;

use design_messages::Said;
use file_ports::Text;
use invariants::Ignoring;
use pipeline::{Stepping, Walk};
use transcript_ports::{Authorship, Body, Cursor, Fed, Instant, Line, Read, Uuid};

use crate::cli::request::ignored::Ignored;

#[derive(Debug)]
pub struct Stop {
    said: Body,
    at: Instant,
    injected: Body,
}

#[derive(Debug, Default)]
pub struct Log {
    last: Option<Body>,
    stops: Vec<Stop>,
}

impl Log {
    const INJECTED: &'static str = "Earlier owner words bearing on this:\n";
    const EVERY: usize = 20;
    const OFFSET: usize = 1;

    pub fn read(log: &Text) -> Log {
        let read = Read::complete(log.read().as_bytes(), Cursor::default()).ignoring(Ignored::Unlogged);
        Walk::stepped(Log::default(), read.into_iter().flatten())
    }

    pub fn held_out(self, after: &Instant) -> Vec<Stop> {
        let placed = self.stops.into_iter().filter(|stop| stop.at > *after);
        let chosen = placed.enumerate().filter(|(index, _stop)| index.checked_rem(Log::EVERY) == Some(Log::OFFSET));
        chosen.map(|(_index, stop)| stop).collect()
    }

    fn injected(self, fed: &Fed) -> Log {
        let injected = Some(fed.text()).filter(|said| said.read().contains(Log::INJECTED));
        let stop = self.last.clone().zip(injected).map(|(said, quotes)| Stop {
            said,
            at: fed.at().clone(),
            injected: quotes.clone(),
        });
        Log { stops: self.stops.into_iter().chain(stop).collect(), ..self }
    }
}

impl Stepping for Log {
    type Item = Line;

    fn stepped(self, line: Line) -> Log {
        match line {
            Line::Said(record) => match record.author() {
                Authorship::Lead => Log { last: Some(record.text().clone()), ..self },
                Authorship::Owner => self,
            },
            Line::Fed(fed) => self.injected(&fed),
            Line::Ended(_) | Line::Skipped(_) | Line::Unrecognised(_) => self,
        }
    }
}

impl Stop {
    pub fn said(&self) -> &Body {
        &self.said
    }

    pub fn before(&self, history: &[Said]) -> Vec<Said> {
        history.iter().filter(|said| AsRef::<Instant>::as_ref(*said) < &self.at).cloned().collect()
    }

    pub fn gold<'history>(&self, history: &'history [Said]) -> BTreeSet<&'history Uuid> {
        history
            .iter()
            .map(AsRef::<Uuid>::as_ref)
            .filter(|uuid| self.injected.read().contains(&format!("\n{uuid} ")))
            .collect()
    }
}
