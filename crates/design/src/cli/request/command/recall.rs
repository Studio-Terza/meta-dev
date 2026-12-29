mod boundary;
mod slice;

use console_ports::Shown;
use design_messages::{OwnerHistory, Said};
use file_ports::Location;
use machine::{Both, Boxed, Edge, Ended, Fetch, Make, Read, Request, State};
use machine_derive::{Asking, Next};
use newtype::{Guarded, Newtype};
use toml_ports::Toml;
use transcript_ports::{Instant, SessionId, Uuid};

use super::super::{Given, Ground, Kept, Place};
use claude_ports::Prompt;
use invariants::Ignoring;

use super::hook::answers::{Answers, Unread};
use super::hook::tree::{Looked, Looking, Tree};
use crate::Outcome;
use crate::cli::Count;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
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
    Seeing(Seeing),
    Looking(Boxed<Looked<Pending>>),
    Judging(Judging),
    Ended(Ended<Result<Uttered, Failure>>),
}

#[derive(Debug)]
pub struct Run {
    rest: Vec<Stop>,
    history: Vec<Said>,
    scored: Vec<Scored>,
    scratch: Place,
    file: Place,
}

#[derive(Debug)]
pub struct Pending {
    stop: Stop,
    run: Run,
}

impl Recall {
    const SESSION: &'static str = "800f3fae-9070-4428-8bf1-c7b62215cee6";
    const AFTER: &'static str = "2026-11-28T08:27:00Z";
    const RECORD: &'static str = "crates/design/recall.toml";
}

impl Edge<&Ground> for Recall {
    type Next = Recalling;

    fn take(self, ground: &Ground) -> Recalling {
        match (self, SessionId::try_new(Recall::SESSION.to_owned())) {
            (Recall::Measured, Ok(session)) => {
                let place = ground.kept(Kept::Agents);
                let file = ground.kept(Kept::Sapling);
                Recalling::Gathering(Gathering {
                    log: Read(ground.transcript(&session).file()),
                    owners: Fetch(OwnerHistory),
                    scratch: Make(place.file()),
                    planted: Read(file.file()),
                    place,
                    file,
                })
            }
            (Recall::Measured, Err(_bad)) => Recalling::Ended(Ended(Err(Failure::Usage))),
            (Recall::Checked, _session) => {
                let record = ground.workspace().joined(&Given::new(Location::from(Recall::RECORD)));
                Recalling::Checking(Checking { record: Read(record.file()) })
            }
        }
    }
}

#[derive(Next, Debug)]
pub enum Recalling {
    Gathering(Gathering),
    Checking(Checking),
    Ended(Ended<Result<Uttered, Failure>>),
}

#[derive(Asking, Debug)]
pub struct Gathering {
    #[asks]
    log: Read,
    #[asks]
    owners: Fetch<OwnerHistory>,
    #[asks]
    scratch: Make,
    #[asks]
    planted: Read,
    place: Place,
    file: Place,
}

#[derive(Asking, Debug)]
pub struct Checking {
    #[asks]
    record: Read,
}

#[derive(Asking, Debug)]
pub struct Seeing {
    #[asks]
    tree: Read,
    pending: Pending,
}

#[derive(Asking, Debug)]
pub struct Judging {
    #[asks]
    judge: Prompt<Uuid>,
    answers: Answers,
    pending: Pending,
}

impl State for Gathering {
    type Next = Scoring;

    fn next(self, Both(log, Both(owners, Both(made, planted))): <Self::Asks as Request>::Answer) -> Scoring {
        let Gathering { place, file, .. } = self;
        let after = Instant::try_new(Recall::AFTER.to_owned()).map_err(|_bad| Failure::Usage);
        match (log, owners, made, after) {
            (Ok(text), Ok(history), Ok(_made), Ok(cutoff)) => match Tree::read(planted) {
                Some(_rooted) => {
                    let mut rest = Log::read(&text).held_out(&cutoff);
                    rest.reverse();
                    let run = Run { rest, history, scored: Vec::new(), scratch: place, file };
                    run.next()
                }
                None => Scoring::Ended(Ended(Err(Failure::Unrooted))),
            },
            (Err(refused), _, _, _) | (_, Err(refused), _, _) | (_, _, Err(refused), _) => {
                Scoring::Ended(Ended(Err(Failure::Refused(refused))))
            }
            (Ok(_text), Ok(_history), Ok(_made), Err(failure)) => Scoring::Ended(Ended(Err(failure))),
        }
    }
}

impl State for Checking {
    type Next = Ended<Result<Uttered, Failure>>;

    fn next(self, record: <Self::Asks as Request>::Answer) -> Ended<Result<Uttered, Failure>> {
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

impl Run {
    fn next(mut self) -> Scoring {
        if let Some(stop) = self.rest.pop() {
            Scoring::Seeing(Seeing { tree: Read(self.file.file()), pending: Pending { stop, run: self } })
        } else {
            let record = Record::of(&self.scored);
            let written = Toml::written(&record).map_err(Failure::Unwritten);
            Scoring::Ended(Ended(written.map(|text| Uttered::new(Shown::said(text), Ok(Outcome::Recalled)))))
        }
    }
}

impl State for Seeing {
    type Next = Scoring;

    fn next(self, planted: <Self::Asks as Request>::Answer) -> Scoring {
        let pending = self.pending;
        let among = pending.stop.before(&pending.run.history);
        let said = pending.stop.said().clone();
        let (scratch, file) = (pending.run.scratch.clone(), pending.run.file.clone());
        let looking = Looking { scratch: &scratch, said: &said, history: &among, file: &file, then: pending };
        Scoring::Looking(Boxed::new(looking.take(Tree::read(planted))))
    }
}

impl Edge<Answers> for Pending {
    type Next = Scoring;

    fn take(self, answers: Answers) -> Scoring {
        match answers.judge(self.stop.said(), &self.run.scratch) {
            Some(judge) => Scoring::Judging(Judging { judge, answers, pending: self }),
            None => self.judged(answers, Count::new(0), Unread::default()),
        }
    }
}

impl Pending {
    fn judged(self, answers: Answers, bearing: Count, judging: Unread) -> Scoring {
        let Pending { stop, run } = self;
        let scored = Scored::of(&stop, &run.history, answers, bearing, judging);
        Run { scored: run.scored.into_iter().chain([scored]).collect(), ..run }.next()
    }
}

impl State for Judging {
    type Next = Scoring;

    fn next(self, judge: <Self::Asks as Request>::Answer) -> Scoring {
        let Judging { answers, pending, .. } = self;
        let unread = Unread::heard(&judge);
        let bearing = judge.ignoring(Ignored::Unreplied).map(|listed| answers.bearing(listed));
        pending.judged(answers, bearing.unwrap_or(Count::new(0)), unread)
    }
}
