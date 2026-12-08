mod boundary;
mod slice;

use console_ports::Shown;
use design_messages::{OwnerHistory, Said};
use file_ports::{Location, Text};
use json_ports::Json;
use machine::{Boxed, Edge, Ended, Fetch, Make, Next, Read, Refusal, State, Write, Written};
use toml_ports::Toml;
use transcript_ports::{Instant, SessionId};

use super::super::{Given, Ground, Kept, Place};
use claude_ports::{Prompt, Reply, Unreplied};
use dispatch_ports::Unanswered;
use invariants::Ignoring;
use newtype::Wrapping;

use super::hook::answers::{Answers, Moment, Unread};
use super::hook::tree::{Building, Grove, Looked, Looking, Planted, Tree};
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
    Planting(Boxed<Building<Rooting>>),
    Rooted(Rooted),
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
#[edge(on = Planted, to = Scoring, by = Rooting::rooted)]
pub struct Rooting {
    run: Run,
}

#[derive(Edge, Debug)]
#[edge(on = Answers, to = Scoring, by = Pending::scored)]
pub struct Pending {
    stop: Stop,
    run: Run,
}

impl Recall {
    const SESSION: &'static str = "800f3fae-9070-4428-8bf1-c7b62215cee6";
    const AFTER: &'static str = "2026-11-28T08:27:00Z";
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
                    file: ground.kept(Kept::Sapling),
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

#[derive(State, Debug)]
#[state(Next = Scoring, by = Recall::gathering)]
pub struct Gathering {
    #[asks]
    log: Read,
    #[asks]
    owners: Fetch<OwnerHistory>,
    #[asks]
    scratch: Make,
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
#[state(Next = Scoring, by = Run::rooted)]
pub struct Rooted {
    #[asks]
    write: Write,
    run: Run,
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
    ) -> Scoring {
        let Gathering { place, file, .. } = state;
        let after = Instant::try_new(Recall::AFTER.to_owned()).map_err(|_bad| Failure::Usage);
        match (log, owners, made, after) {
            (Ok(text), Ok(history), Ok(_made), Ok(cutoff)) => {
                let mut rest = Log::read(&text).held_out(&cutoff);
                rest.reverse();
                let before = |said: &&Said| AsRef::<Instant>::as_ref(*said) < &cutoff;
                let rooted: Vec<Said> = history.iter().filter(before).cloned().collect();
                let run = Run { rest, history, scored: Vec::new(), scratch: place.clone(), file };
                Scoring::Planting(Boxed::new(Grove::planted(&rooted, &place, Rooting { run })))
            }
            (Err(refused), _, _, _) | (_, Err(refused), _, _) | (_, _, Err(refused), _) => {
                Scoring::Ended(Ended(Err(Failure::Refused(refused))))
            }
            (Ok(_text), Ok(_history), Ok(_made), Err(failure)) => Scoring::Ended(Ended(Err(failure))),
        }
    }

    pub fn checking(_: Checking, record: Result<Text, Refusal>) -> Ended<Result<Uttered, Failure>> {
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

impl Rooting {
    fn rooted(self, planted: Planted) -> Scoring {
        let unread = planted.unread().summed();
        let file = self.run.file.clone();
        match (unread.into_inner(), Json::Compact.written(&planted.tree())) {
            (0, Ok(json)) => Scoring::Rooted(Rooted { write: Write(file.file(), Text::new(json)), run: self.run }),
            (0, Err(unrendered)) => Scoring::Ended(Ended(Err(Failure::Unplanted(unrendered)))),
            (_failed, _json) => Scoring::Ended(Ended(Err(Failure::Unbuilt))),
        }
    }
}

impl Run {
    pub fn rooted(state: Rooted, written: Result<Written, Refusal>) -> Scoring {
        match written {
            Ok(_written) => state.run.next(),
            Err(refused) => Scoring::Ended(Ended(Err(Failure::Refused(refused)))),
        }
    }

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
        let said = pending.stop.said().clone();
        let (scratch, file) = (pending.run.scratch.clone(), pending.run.file.clone());
        let looking =
            Looking { scratch: &scratch, said: &said, moment: Moment::Stopping, history: &among, file: &file };
        Scoring::Looking(Boxed::new(Grove::looked(looking, Tree::read(planted), pending)))
    }

    fn scored(self, answers: Answers) -> Scoring {
        match answers.judge(self.stop.said(), &self.run.scratch) {
            Some(judge) => Scoring::Judging(Judging { judge, answers, pending: self }),
            None => self.judged(answers, Count::new(0), Unread::default()),
        }
    }

    fn judged(self, answers: Answers, bearing: Count, judging: Unread) -> Scoring {
        let Pending { stop, mut run } = self;
        run.scored.push(Scored::of(&stop, &run.history, answers, bearing, judging));
        run.next()
    }

    pub fn judging(state: Judging, judge: Result<Reply, Unanswered<Unreplied>>) -> Scoring {
        let Judging { answers, pending, .. } = state;
        let bearing = judge.as_ref().ignoring(Ignored::Unreplied).and_then(|reply| answers.bearing(reply));
        let unread = Unread::heard(judge, bearing.as_ref());
        pending.judged(answers, bearing.unwrap_or(Count::new(0)), unread)
    }
}
