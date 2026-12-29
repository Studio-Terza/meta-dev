mod boundary;
mod slice;

use console_ports::Shown;
use design_messages::{OwnerHistory, Said};
use file_ports::Location;
use machine::{Boxed, Edge, Ended, Fetch, Make, Read, Request, State};
use machine_derive::{Asking, Next};
use newtype::{Guarded, Newtype};
use toml_ports::Toml;
use transcript_ports::{Instant, SessionId, Uuid};

use super::super::{Given, Ground};
use claude_ports::Prompt;
use invariants::Ignoring;

use super::hook::answers::{Answers, Asked, Unread};
use super::hook::plot::Plot;
use super::hook::tree::{Inquiry, Looked, Tree};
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
    plot: Plot,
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
                let plot = Plot::measured(ground);
                Recalling::Gathering(Gathering {
                    log: Read::new(ground.transcript(&session).file()),
                    owners: Fetch::new(OwnerHistory),
                    scratch: plot.make(),
                    planted: plot.read(),
                    plot,
                })
            }
            (Recall::Measured, Err(_bad)) => Recalling::Ended(Ended::new(Err(Failure::Usage))),
            (Recall::Checked, _session) => {
                let record = ground.workspace().joined(&Given::new(Location::from(Recall::RECORD)));
                Recalling::Checking(Checking { record: Read::new(record.file()) })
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
    plot: Plot,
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

    fn next(self, GatheringAsks { log, owners, scratch: made, planted }: <Self::Asks as Request>::Answer) -> Scoring {
        let plot = self.plot;
        let after = Instant::try_new(Recall::AFTER.to_owned()).map_err(|_bad| Failure::Usage);
        match (log, owners, made, after) {
            (Ok(text), Ok(history), Ok(_made), Ok(cutoff)) => match Tree::read(planted) {
                Some(_rooted) => {
                    let mut rest = Log::read(&text).held_out(&cutoff);
                    rest.reverse();
                    Run { rest, history, scored: Vec::new(), plot }.next()
                }
                None => Scoring::Ended(Ended::new(Err(Failure::Unrooted))),
            },
            (Err(refused), _, _, _) | (_, Err(refused), _, _) | (_, _, Err(refused), _) => {
                Scoring::Ended(Ended::new(Err(Failure::Refused(refused))))
            }
            (Ok(_text), Ok(_history), Ok(_made), Err(failure)) => Scoring::Ended(Ended::new(Err(failure))),
        }
    }
}

impl State for Checking {
    type Next = Ended<Result<Uttered, Failure>>;

    fn next(self, record: <Self::Asks as Request>::Answer) -> Ended<Result<Uttered, Failure>> {
        let read = record
            .map_err(Failure::Unfiled)
            .and_then(|text| Toml::read::<Record>(text.read()).map_err(Failure::Unrecorded));
        Ended::new(read.and_then(|measured| match measured.judged() {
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
            Scoring::Seeing(Seeing { tree: self.plot.read(), pending: Pending { stop, run: self } })
        } else {
            let record = Record::of(&self.scored);
            let written = Toml::written(&record).map_err(Failure::Unwritten);
            Scoring::Ended(Ended::new(written.map(|text| Uttered::new(Shown::said(text), Ok(Outcome::Recalled)))))
        }
    }
}

impl State for Seeing {
    type Next = Scoring;

    fn next(self, planted: <Self::Asks as Request>::Answer) -> Scoring {
        let pending = self.pending;
        let among = pending.stop.before(&pending.run.history);
        let inquiry = Inquiry::new(pending.stop.said(), among, pending.run.plot.clone());
        Scoring::Looking(Boxed::new(inquiry.looked(Tree::read(planted), pending)))
    }
}

impl Edge<Answers> for Pending {
    type Next = Scoring;

    fn take(self, answers: Answers) -> Scoring {
        match answers.judge(&Asked::new(self.stop.said()), &self.run.plot) {
            Some(judge) => Scoring::Judging(Judging { judge, answers, pending: self }),
            None => self.judged(&answers, Count::new(0), Unread::default()),
        }
    }
}

impl Pending {
    fn judged(self, answers: &Answers, bearing: Count, judging: Unread) -> Scoring {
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
        pending.judged(&answers, bearing.unwrap_or(Count::new(0)), unread)
    }
}
