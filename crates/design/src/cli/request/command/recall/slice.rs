use std::collections::BTreeSet;

use design_messages::Said;
use file_ports::Text;
use invariants::Ignoring;
use transcript_ports::{Authorship, Body, Cursor, Fed, Instant, Line, Read, SessionId, Uuid};

use crate::cli::failure::Failure;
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slice {
    Tune,
    Fresh,
}

#[derive(Clone, Debug)]
pub struct Window {
    pub after: Instant,
    pub until: Option<Instant>,
}

impl Slice {
    const LEAD: &'static str = "800f3fae-9070-4428-8bf1-c7b62215cee6";
    const WORK: &'static str = "c6e51eee-a5a7-4fb8-ac0c-2e6799c6d6a6";
    const TUNED: &'static str = "2026-11-28T08:27:00Z";
    const FRESH: &'static str = "2026-12-05T21:30:00Z";
    const SHUT: &'static str = "2026-12-07T18:00:00Z";
    const EVERY: usize = 20;
    const OFFSET: usize = 1;

    pub fn sessions(self) -> Result<Vec<SessionId>, Failure> {
        let named = match self {
            Slice::Tune => vec![Slice::LEAD],
            Slice::Fresh => vec![Slice::LEAD, Slice::WORK],
        };
        named.into_iter().map(|session| SessionId::try_new(session.to_owned()).map_err(|_bad| Failure::Usage)).collect()
    }

    pub fn window(self) -> Result<Window, Failure> {
        let at = |text: &str| Instant::try_new(text.to_owned()).map_err(|_bad| Failure::Usage);
        match self {
            Slice::Tune => Ok(Window { after: at(Slice::TUNED)?, until: None }),
            Slice::Fresh => Ok(Window { after: at(Slice::FRESH)?, until: Some(at(Slice::SHUT)?) }),
        }
    }

    pub fn held_out(self, logs: Vec<Log>, window: &Window) -> Vec<Stop> {
        let mut stops: Vec<Stop> = logs.into_iter().flat_map(|log| log.stops).collect();
        stops.sort_by(|left, right| left.at.cmp(&right.at));
        let inside = |stop: &Stop| stop.at > window.after && window.until.as_ref().is_none_or(|until| stop.at < *until);
        let placed = stops.into_iter().filter(inside).enumerate();
        let chosen = placed.filter(|(index, _stop)| match self {
            Slice::Tune => index.checked_rem(Slice::EVERY) == Some(Slice::OFFSET),
            Slice::Fresh => true,
        });
        chosen.map(|(_index, stop)| stop).collect()
    }
}

impl Log {
    const INJECTED: &'static str = "Earlier owner words bearing on this";

    pub fn read(log: &Text) -> Log {
        let read = Read::complete(log.read().as_bytes(), Cursor::default()).ignoring(Ignored::Unlogged);
        read.into_iter().flatten().fold(Log::default(), Log::heard)
    }

    fn heard(self, line: Line) -> Log {
        match line {
            Line::Said(record) => match record.author() {
                Authorship::Lead => Log { last: Some(record.text().clone()), ..self },
                Authorship::Owner => self,
            },
            Line::Fed(fed) => self.injected(&fed),
            Line::Ended(_) | Line::Skipped(_) | Line::Unrecognised(_) => self,
        }
    }

    fn injected(mut self, fed: &Fed) -> Log {
        let injected = Some(fed.text()).filter(|said| said.read().contains(Log::INJECTED));
        let stop = self.last.clone().zip(injected).map(|(said, quotes)| Stop {
            said,
            at: fed.at().clone(),
            injected: quotes.clone(),
        });
        self.stops.extend(stop);
        self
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
