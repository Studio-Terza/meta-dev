use std::collections::BTreeSet;

use design_messages::Said;
use file_ports::{Bytes, Text};
use number_ports::Count;
use pipeline::{Stepping, Walk};
use toml_derive::Configured;
use transcript_ports::{Authorship, Body, Cursor, Fed, Instant, Line, Read, SessionId, Uuid};

use crate::cli::request::{Ground, Place};

#[derive(Configured, serde::Deserialize, Debug)]
#[configured("sample.toml")]
pub struct Sample {
    session: SessionId,
    after: Instant,
    every: Count,
    offset: Count,
}

#[derive(Clone, Debug)]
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

#[derive(derive_more::Display, Clone, Copy, Debug)]
enum Injected<'said> {
    #[display("Earlier owner words bearing on this:\n")]
    Heading,
    #[display("\n{_0} ")]
    Quote(&'said Uuid),
}

impl Sample {
    pub fn transcript(&self, ground: &Ground) -> Place {
        ground.transcript(&self.session)
    }

    pub fn preceding(&self, history: Vec<Said>) -> Vec<Said> {
        history.into_iter().filter(|said| said.made(|_uuid, at, _body| at < &self.after)).collect()
    }

    pub fn chosen(&self, log: &Text) -> Vec<Stop> {
        let read = Walk::stepped(Log::default(), Read::complete(&Bytes::from(log), Cursor::default()));
        let placed: Vec<Stop> = read.stops.into_iter().filter(|stop| stop.at > self.after).collect();
        self.every.chunked(&placed).iter().filter_map(|stops| self.offset.held(stops).cloned()).collect()
    }
}

impl Log {
    fn injected(self, fed: &Fed) -> Log {
        let heading = Text::told(&Injected::Heading);
        let stop = fed.made(|_placed, at, text| {
            let injected = Some(text).filter(|said| said.said(|read| read.as_ref().contains(heading.as_ref())));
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
        self.injected.said(|read| {
            named.filter(|uuid| read.as_ref().contains(Text::told(&Injected::Quote(uuid)).as_ref())).collect()
        })
    }
}
