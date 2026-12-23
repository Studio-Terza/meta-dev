mod boundary;
mod slice;

use console_ports::Shown;
use design_messages::{OwnerHistory, Said};
use file_ports::{Joint, Text};
use machine::{Boxed, Ended, Fetch, Make, Read, Refusal, Written};
use machine_derive::{Driven, Edge, State};
use toml_ports::{Configured, Toml};
use transcript_ports::Body;

use super::super::{Given, Ground, Kept, Place, Spot};
use claude_ports::{Prompt, Reply, Unreplied};
use dispatch_ports::Unanswered;
use invariants::Ignoring;

use super::hook::answers::{Answers, Unread};
use super::hook::tree::{Grove, Looked, Looking, Tree};
use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::uttered::Uttered;
use boundary::{Record, Scored, Verdict};
use number_ports::Count;
pub use slice::Sample;
use slice::Stop;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recall {
    Measured,
    Checked,
}

#[derive(Driven, Debug)]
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

#[derive(Edge, Debug)]
#[edge(on = Answers, to = Scoring, by = Pending::scored)]
pub struct Pending {
    stop: Stop,
    run: Run,
}

impl Recall {
    pub fn begun(self, ground: &Ground) -> Result<Recalling, Failure> {
        match self {
            Recall::Measured => {
                let sample = Sample::configured().map_err(Failure::Unconfigured)?;
                let place = ground.kept(Kept::Agents);
                let file = ground.kept(Kept::Sapling);
                Ok(Recalling::Gathering(Gathering {
                    log: Read(sample.transcript(ground).file()),
                    sample,
                    owners: Fetch(OwnerHistory),
                    scratch: Make(place.file()),
                    planted: Read(file.file()),
                    place,
                    file,
                }))
            }
            Recall::Checked => {
                let record = ground.workspace().joined(&Given::told(&Spot::Recall));
                Ok(Recalling::Checking(Checking { record: Read(record.file()) }))
            }
        }
    }
}

#[derive(Driven, Debug)]
pub enum Recalling {
    Gathering(Gathering),
    Checking(Checking),
}

#[derive(State, Debug)]
#[state(Next = Scoring, by = Recall::gathering)]
pub struct Gathering {
    #[asks]
    log: Read,
    #[asks]
    owners: Fetch<OwnerHistory>,
    #[asks]
    scratch: Make,
    #[asks]
    planted: Read,
    sample: Sample,
    place: Place,
    file: Place,
}

#[derive(State, Debug)]
#[state(Next = Ended<Result<Uttered, Failure>>, by = Recall::checking)]
pub struct Checking {
    #[asks]
    record: Read,
}

#[derive(State, Debug)]
#[state(Next = Scoring, by = Pending::seeing)]
pub struct Seeing {
    #[asks]
    tree: Read,
    pending: Pending,
}

#[derive(State, Debug)]
#[state(Next = Scoring, by = Pending::judging)]
pub struct Judging {
    #[asks]
    judge: Prompt,
    answers: Answers,
    pending: Pending,
}

impl Recall {
    pub fn gathering(
        state: Gathering,
        log: Result<Text, Refusal>,
        owners: Result<Vec<Said>, Refusal>,
        made: Result<Written, Refusal>,
        planted: Result<Text, Refusal>,
    ) -> Scoring {
        let Gathering { sample, place, file, .. } = state;
        match (log, owners, made) {
            (Ok(text), Ok(history), Ok(_made)) => match Tree::read(planted) {
                Some(_rooted) => {
                    let rest = sample.chosen(&text).into_iter().rev().collect();
                    let run = Run { rest, history, scored: Vec::new(), scratch: place, file };
                    run.next()
                }
                None => Scoring::Ended(Ended(Err(Failure::Unrooted))),
            },
            (Err(refused), _, _) | (_, Err(refused), _) | (_, _, Err(refused)) => {
                Scoring::Ended(Ended(Err(Failure::Refused(refused))))
            }
        }
    }

    pub fn checking(_: Checking, record: Result<Text, Refusal>) -> Ended<Result<Uttered, Failure>> {
        let read =
            record.map_err(Failure::Unfiled).and_then(|text| Toml::read::<Record>(&text).map_err(Failure::Unrecorded));
        Ended(read.and_then(|measured| match measured.judged() {
            Verdict::Held => {
                let shown = Shown::said(Joint::Lines.joining([measured.measures()]));
                Ok(Uttered::new(shown, Ok(Outcome::Recalled)))
            }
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

impl Pending {
    pub fn seeing(state: Seeing, planted: Result<Text, Refusal>) -> Scoring {
        let pending = state.pending;
        let among = pending.stop.before(&pending.run.history);
        let said = pending.stop.made(Body::clone);
        let (scratch, file) = (pending.run.scratch.clone(), pending.run.file.clone());
        let looking = Looking { scratch: &scratch, said: &said, history: &among, file: &file };
        Scoring::Looking(Boxed::new(Grove::looked(looking, Tree::read(planted), pending)))
    }

    fn scored(self, answers: Answers) -> Scoring {
        match self.stop.made(|said| answers.judge(said, &self.run.scratch)) {
            Some(judge) => Scoring::Judging(Judging { judge, answers, pending: self }),
            None => self.judged(answers, Count::default(), Unread::default()),
        }
    }

    fn judged(self, answers: Answers, bearing: Count, judging: Unread) -> Scoring {
        let Pending { stop, run } = self;
        let scored = Scored::of(&stop, &run.history, answers, bearing, judging);
        Run { scored: run.scored.into_iter().chain([scored]).collect(), ..run }.next()
    }

    pub fn judging(state: Judging, judge: Result<Reply, Unanswered<Unreplied>>) -> Scoring {
        let Judging { answers, pending, .. } = state;
        let bearing = judge.as_ref().ignoring(Ignored::Unreplied).and_then(|reply| answers.bearing(reply));
        let unread = Unread::heard(judge, bearing.as_ref());
        pending.judged(answers, bearing.unwrap_or_default(), unread)
    }
}
