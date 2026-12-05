mod boundary;
mod compare;
mod slice;

use console_ports::Shown;
use design_messages::{OwnerHistory, Said};
use file_ports::{Location, Text};
use machine::{Boxed, Edge, Ended, Fetch, Make, Next, Read, Refusal, Written, steps};
use toml_ports::Toml;
use transcript_ports::{Instant, SessionId};

use super::super::{Given, Ground, Kept, Place};
use claude_ports::{Prompt, Reply, Unreplied};
use dispatch_ports::Unanswered;
use invariants::Ignoring;

use super::hook::answers::{Answers, Moment, Search, Unread};
use crate::Outcome;
use crate::cli::Count;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::uttered::Uttered;
use boundary::{Record, Scored, Verdict};
use compare::{Comparing, Run};
use slice::{Log, Stop};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recall {
    Measured,
    Compared,
    Checked,
}

#[derive(Next, Debug)]
pub enum Scoring {
    Searching(Boxed<Search<Pending>>),
    Judging(Judging),
    Comparing(Boxed<Comparing>),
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
    const RECORD: &'static str = "crates/design/recall.toml";

    pub fn begun(self, ground: &Ground) -> Result<Recalling, Failure> {
        match self {
            Recall::Measured | Recall::Compared => {
                let session = SessionId::try_new(Recall::SESSION.to_owned()).map_err(|_bad| Failure::Usage)?;
                let place = ground.kept(Kept::Agents);
                Ok(Recalling::Gathering(Gathering {
                    log: Read(ground.transcript(&session).file()),
                    owners: Fetch(OwnerHistory),
                    scratch: Make(place.file()),
                    place,
                    recall: self,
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
        recall: Recall,
        log: Result<Text, Refusal>,
        owners: Result<Vec<Said>, Refusal>,
        made: Result<Written, Refusal>,
    ) -> Scoring {
        let after = Instant::try_new(Recall::AFTER.to_owned()).map_err(|_bad| Failure::Usage);
        match (log, owners, made, after) {
            (Ok(text), Ok(history), Ok(_made), Ok(cutoff)) => {
                let mut stops = Log::read(&text).held_out(&cutoff);
                stops.reverse();
                match recall {
                    Recall::Compared => {
                        Scoring::Comparing(Boxed::new(Run::begun(stops, history, cutoff, place.clone())))
                    }
                    Recall::Measured | Recall::Checked => Pending::next(stops, history, Vec::new(), place.clone()),
                }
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
        Ended(read.and_then(|measured| match measured.judged() {
            Verdict::Held => {
                let shown = Shown::said(format!("{}\n", measured.measures().read()));
                Ok(Uttered::new(shown, Ok(Outcome::Recalled)))
            }
            Verdict::Stale(recorded) => Err(Failure::Stale { recorded, current: Record::digest() }),
            Verdict::Unread(unread) => Err(Failure::Unread(unread)),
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
        match answers.judge(self.stop.said(), &self.scratch) {
            Some(judge) => Scoring::Judging(Judging { judge, answers, pending: self }),
            None => self.judged(answers, Count::new(0), Unread::none()),
        }
    }

    fn judged(self, answers: Answers, bearing: Count, judging: Unread) -> Scoring {
        let Pending { stop, rest, history, mut scored, scratch } = self;
        scored.push(Scored::of(&stop, &history, answers, bearing, judging));
        Pending::next(rest, history, scored, scratch)
    }

    #[asks(judge: Prompt)]
    pub fn judging(answers: Answers, pending: Pending, judge: Result<Reply, Unanswered<Unreplied>>) -> Scoring {
        let bearing = judge.as_ref().ignoring(Ignored::Unreplied).and_then(|reply| answers.bearing(reply));
        let unread = Unread::none().counted(judge, bearing.as_ref());
        pending.judged(answers, bearing.unwrap_or(Count::new(0)), unread)
    }
}
