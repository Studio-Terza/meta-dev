mod boundary;
mod slice;

use console_ports::Shown;
use design_messages::{OwnerHistory, Said};
use file_ports::{Location, Text};
use machine::{Boxed, Edge, Ended, Fetch, Make, Next, Read, Refusal, Written, steps};
use toml_ports::Toml;
use transcript_ports::{Instant, SessionId};

use super::super::{Given, Ground, Kept, Place};
use super::hook::answers::{Answers, Moment, Search};
use crate::Outcome;
use crate::cli::Permille;
use crate::cli::failure::Failure;
use crate::cli::uttered::Uttered;
use boundary::{Record, Scored, Verdict};
use slice::{Log, Stop};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recall {
    Measured,
    Checked,
}

#[derive(Next, Debug)]
pub enum Scoring {
    Searching(Boxed<Search<Pending>>),
    Ended(Ended<Result<Uttered, Failure>>),
}

#[derive(Edge, Debug)]
#[edge(on = Answers, to = Scoring, by = Pending::scored)]
pub struct Pending {
    stop: Stop,
    rest: Vec<Stop>,
    history: Vec<Said>,
    scored: Vec<Scored>,
    scratch: Place,
}

impl Recall {
    const SESSION: &'static str = "800f3fae-9070-4428-8bf1-c7b62215cee6";
    const AFTER: &'static str = "2026-11-28T08:27:00Z";
    const FLOOR: Permille = Permille::new(510);
    const RECORD: &'static str = "crates/design/recall.toml";

    pub fn begun(self, ground: &Ground) -> Result<Recalling, Failure> {
        match self {
            Recall::Measured => {
                let session = SessionId::try_new(Recall::SESSION.to_owned()).map_err(|_bad| Failure::Usage)?;
                let place = ground.kept(Kept::Agents);
                Ok(Recalling::Gathering(Gathering {
                    log: Read(ground.transcript(&session).file()),
                    owners: Fetch(OwnerHistory),
                    scratch: Make(place.file()),
                    place,
                }))
            }
            Recall::Checked => {
                let record = ground.workspace().joined(&Given::new(Location::from(Recall::RECORD)));
                Ok(Recalling::Checking(Checking { record: Read(record.file()) }))
            }
        }
    }
}

#[derive(Next, Debug)]
pub enum Recalling {
    Gathering(Gathering),
    Checking(Checking),
}

#[steps]
impl Recall {
    #[asks(log: Read, owners: Fetch<OwnerHistory>, scratch: Make)]
    pub fn gathering(
        place: &Place,
        log: Result<Text, Refusal>,
        owners: Result<Vec<Said>, Refusal>,
        made: Result<Written, Refusal>,
    ) -> Scoring {
        let after = Instant::try_new(Recall::AFTER.to_owned()).map_err(|_bad| Failure::Usage);
        match (log, owners, made, after) {
            (Ok(text), Ok(history), Ok(_made), Ok(cutoff)) => {
                let mut stops = Log::read(&text).held_out(&cutoff);
                stops.reverse();
                Pending::next(stops, history, Vec::new(), place.clone())
            }
            (Err(refused), _, _, _) | (_, Err(refused), _, _) | (_, _, Err(refused), _) => {
                Scoring::Ended(Ended(Err(Failure::Refused(refused))))
            }
            (Ok(_text), Ok(_history), Ok(_made), Err(failure)) => Scoring::Ended(Ended(Err(failure))),
        }
    }

    #[asks(record: Read)]
    pub fn checking(record: Result<Text, Refusal>) -> Ended<Result<Uttered, Failure>> {
        let read = record
            .map_err(Failure::Unfiled)
            .and_then(|text| Toml::read::<Record>(text.read()).map_err(Failure::Unrecorded));
        Ended(read.and_then(|measured| match measured.judged(Recall::FLOOR) {
            Verdict::Held(kept) => {
                let shown = Shown::said(format!(
                    "kept recall {kept} per mille, at or over the floor of {}; {}\n",
                    Recall::FLOOR,
                    measured.precision().read()
                ));
                Ok(Uttered::new(shown, Ok(Outcome::Recalled)))
            }
            Verdict::Stale(recorded) => Err(Failure::Stale { recorded, current: Record::digest() }),
            Verdict::Unread(unread) => Err(Failure::Unread(unread)),
            Verdict::Under(kept) => Err(Failure::Under { kept, floor: Recall::FLOOR }),
        }))
    }
}

#[steps]
impl Pending {
    fn next(mut rest: Vec<Stop>, history: Vec<Said>, scored: Vec<Scored>, scratch: Place) -> Scoring {
        if let Some(stop) = rest.pop() {
            let among = stop.before(&history);
            let said = stop.said().clone();
            let place = scratch.clone();
            let pending = Pending { stop, rest, history, scored, scratch };
            Scoring::Searching(Boxed::new(Answers::searched(&place, &said, Moment::Stopping, &among, pending)))
        } else {
            let record = Record::of(&scored);
            let written = Toml::written(&record).map_err(Failure::Unwritten);
            Scoring::Ended(Ended(written.map(|text| Uttered::new(Shown::said(text), Ok(Outcome::Recalled)))))
        }
    }

    fn scored(self, answers: Answers) -> Scoring {
        let Pending { stop, rest, history, mut scored, scratch } = self;
        scored.push(Scored::of(&stop, &history, answers));
        Pending::next(rest, history, scored, scratch)
    }
}
