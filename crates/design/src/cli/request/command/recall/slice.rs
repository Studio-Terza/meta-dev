use std::collections::BTreeSet;

use design_messages::Said;
use file_ports::{Bytes, Text};
use pipeline::{Stepping, Walk};
use transcript_ports::{Authorship, Body, Cursor, Fed, Instant, Line, Read, Uuid};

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
        Walk::stepped(Log::default(), Read::complete(&Bytes::from(log), Cursor::default()))
    }

    pub fn held_out(self, after: &Instant) -> impl Iterator<Item = Stop> {
        let placed = self.stops.into_iter().filter(|stop| stop.at > *after);
        let chosen = placed.enumerate().filter(|(index, _stop)| index.checked_rem(Log::EVERY) == Some(Log::OFFSET));
        chosen.map(|(_index, stop)| stop)
    }

    fn injected(self, fed: &Fed) -> Log {
        let stop = fed.made(|_placed, at, text| {
            let injected = Some(text).filter(|said| said.said(|read| read.as_ref().contains(Log::INJECTED)));
            self.last.clone().zip(injected).map(|(said, quotes)| Stop {
                said,
                at: at.clone(),
                injected: quotes.clone(),
            })
        });
        Log { stops: self.stops.into_iter().chain(stop).collect(), ..self }
    }
}

impl Stepping for Log {
    type Item = Line;

    fn stepped(self, line: Line) -> Log {
        match line {
            Line::Said(record) => record.made(|_uuid, _parent, _session, _at, author, text| match author {
                Authorship::Lead => Log { last: Some(text.clone()), ..self },
                Authorship::Owner => self,
            }),
            Line::Fed(fed) => self.injected(&fed),
            Line::Ended(_) | Line::Skipped(_) | Line::Unrecognised(_) => self,
        }
    }
}

impl Stop {
    pub fn made<'held, Held>(&'held self, built: impl FnOnce(&'held Body) -> Held) -> Held {
        built(&self.said)
    }

    pub fn before(&self, history: &[Said]) -> Vec<Said> {
        history.iter().filter(|said| said.made(|_uuid, at, _body| at < &self.at)).cloned().collect()
    }

    pub fn gold<'history>(&self, history: &'history [Said]) -> BTreeSet<&'history Uuid> {
        let named = history.iter().map(|said| said.made(|uuid, _at, _body| uuid));
        self.injected.said(|quotes| {
            named.filter(|uuid| quotes.as_ref().contains(Text::told(&format_args!("\n{uuid} ")).as_ref())).collect()
        })
    }
}
