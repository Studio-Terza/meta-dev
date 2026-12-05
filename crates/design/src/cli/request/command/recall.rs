mod boundary;
mod slice;

use std::collections::BTreeSet;

use claude_ports::{Prompt, Reply, Unreplied};
use console_ports::Shown;
use design_messages::{OwnerHistory, Said};
use dispatch_ports::Unanswered;
use file_ports::{Location, Text};
use invariants::Ignoring;
use machine::{Boxed, Edge, Ended, Fetch, Make, Next, Read, Refusal, Written, steps};
use newtype::Wrapping;
use toml_ports::Toml;
use transcript_ports::{Instant, SessionId, Uuid};

use super::super::{Given, Ground, Kept, Place};
use super::hook::answers::{Answers, Moment, Unread};
use super::hook::brute::{Brute, Search};
use super::hook::tree::{Building, Grove, Growing, Planted, Sought, Tree};
use crate::Outcome;
use crate::cli::Permille;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::uttered::Uttered;
use boundary::{Arm, Comparison, Opened, Pass, Passed, Record, Scored, Showing, Verdict};
use slice::{Log, Stop};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recall {
    Measured,
    Compared,
    Checked,
}

#[derive(Next, Debug)]
pub enum Scoring {
    Planting(Boxed<Building<Rooting>>),
    Searching(Boxed<Search<Pending>>),
    Growing(Boxed<Growing<Grafting>>),
    Seeking(Boxed<Sought<Pending>>),
    Judging(Boxed<Judging>),
    Ended(Ended<Result<Uttered, Failure>>),
}

#[derive(Debug)]
pub struct Run {
    recall: Recall,
    open: Option<Opened>,
    rest: Vec<Stop>,
    passes: Vec<Pass>,
    history: Vec<Said>,
    scored: Vec<Scored>,
    passed: Vec<Passed>,
    showings: Vec<Showing>,
    rooted: Tree,
    grown: Tree,
    cutoff: Instant,
    through: Instant,
    scratch: Place,
}

#[derive(Edge, Debug)]
#[edge(on = Planted, to = Scoring, by = Rooting::rooted)]
pub struct Rooting {
    run: Run,
}

#[derive(Edge, Debug)]
#[edge(on = Planted, to = Scoring, by = Grafting::grafted)]
pub struct Grafting {
    stop: Stop,
    run: Run,
}

#[derive(Edge, Debug)]
#[edge(on = Answers, to = Scoring, by = Pending::scored)]
pub struct Pending {
    stop: Stop,
    unread: Unread,
    run: Run,
}

impl Recall {
    const SESSION: &'static str = "800f3fae-9070-4428-8bf1-c7b62215cee6";
    const AFTER: &'static str = "2026-11-28T08:27:00Z";
    const FLOOR: Permille = Permille::new(510);
    const RECORD: &'static str = "crates/design/recall.toml";
    const SEARCH: Arm = Arm::Brute;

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

    fn passes(self, stops: &[Stop]) -> Vec<Pass> {
        match self {
            Recall::Compared => Pass::compared(stops),
            Recall::Measured | Recall::Checked => Pass::whole(Recall::SEARCH, stops),
        }
    }

    fn planted(run: Run) -> Scoring {
        if let Some(_tree) = run.passes.iter().find(|pass| pass.opened.arm == Arm::Tree) {
            let before = |said: &&Said| AsRef::<Instant>::as_ref(*said) < &run.cutoff;
            let rooted: Vec<Said> = run.history.iter().filter(before).cloned().collect();
            let scratch = run.scratch.clone();
            Scoring::Planting(Boxed::new(Grove::planted(&rooted, &scratch, Rooting { run })))
        } else {
            run.turned()
        }
    }

    fn written(self, passed: Vec<Passed>, rooted: &Tree, showings: Vec<Showing>) -> Scoring {
        let written = match self {
            Recall::Compared => Toml::written(&Comparison::of(passed, rooted, showings)),
            Recall::Measured | Recall::Checked => {
                let record = passed.into_iter().next().map(Passed::record);
                Toml::written(&record.unwrap_or_else(|| Record::of(&[])))
            }
        };
        let uttered = written.map_err(Failure::Unwritten);
        Scoring::Ended(Ended(uttered.map(|text| Uttered::new(Shown::said(text), Ok(Outcome::Recalled)))))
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
                let stops = Log::read(&text).held_out(&cutoff);
                let run = Run {
                    recall,
                    open: None,
                    rest: Vec::new(),
                    passes: recall.passes(&stops),
                    history,
                    scored: Vec::new(),
                    passed: Vec::new(),
                    showings: Vec::new(),
                    rooted: Tree::default(),
                    grown: Tree::default(),
                    through: cutoff.clone(),
                    cutoff,
                    scratch: place.clone(),
                };
                Recall::planted(run)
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
                let shown =
                    Shown::said(format!("kept recall {kept} per mille, at or over the floor of {}\n", Recall::FLOOR));
                Ok(Uttered::new(shown, Ok(Outcome::Recalled)))
            }
            Verdict::Stale(recorded) => Err(Failure::Stale { recorded, current: Record::digest() }),
            Verdict::Unread(unread) => Err(Failure::Unread(unread)),
            Verdict::Under(kept) => Err(Failure::Under { kept, floor: Recall::FLOOR }),
        }))
    }
}

impl Run {
    fn turned(mut self) -> Scoring {
        if let Some(stop) = self.rest.pop() {
            self.searched(stop)
        } else {
            let scored = std::mem::take(&mut self.scored);
            self.passed.extend(self.open.take().map(|open| Passed::new(open, &scored)));
            match self.passes.pop() {
                Some(pass) => self.opened(pass),
                None => self.recall.written(self.passed, &self.rooted, self.showings),
            }
        }
    }

    fn opened(self, pass: Pass) -> Scoring {
        let Pass { opened, first, rest } = pass;
        let (grown, through) = (self.rooted.clone(), self.cutoff.clone());
        Run { open: Some(opened), rest, grown, through, ..self }.searched(first)
    }

    fn rooted(self, rooted: Tree) -> Run {
        Run { rooted, ..self }
    }

    fn grafted(self, grown: Tree, through: Instant) -> Run {
        Run { grown, through, ..self }
    }

    fn scored(mut self, scored: Scored) -> Run {
        self.scored.push(scored);
        self
    }

    fn searched(self, stop: Stop) -> Scoring {
        let scratch = self.scratch.clone();
        match self.open.map_or(Recall::SEARCH, |open| open.arm) {
            Arm::Brute => {
                let among = stop.before(&self.history);
                let said = stop.said().clone();
                let pending = Pending { stop, unread: Unread::of::<Tree>(&[]), run: self };
                Scoring::Searching(Boxed::new(Brute::searched(&scratch, &said, Moment::Stopping, &among, pending)))
            }
            Arm::Tree => {
                let fresh = stop.since(&self.through, &self.history);
                let grown = self.grown.clone();
                Scoring::Growing(Boxed::new(Grove::attached(grown, &fresh, &scratch, Grafting { stop, run: self })))
            }
        }
    }
}

impl Rooting {
    fn rooted(self, planted: Planted) -> Scoring {
        let failed = planted.unread().failed();
        match failed.into_inner() {
            0 => self.run.rooted(planted.tree()).turned(),
            _failed => Scoring::Ended(Ended(Err(Failure::Unread(failed)))),
        }
    }
}

impl Grafting {
    fn grafted(self, planted: Planted) -> Scoring {
        let Grafting { stop, run: before } = self;
        let unread = planted.unread();
        let grown = planted.tree();
        let among = stop.before(&before.history);
        let said = stop.said().clone();
        let scratch = before.scratch.clone();
        let run = before.grafted(grown.clone(), stop.at().clone());
        let pending = Pending { stop, unread, run };
        Scoring::Seeking(Boxed::new(Grove::searched(&scratch, &said, Moment::Stopping, &grown, &among, pending)))
    }
}

impl Pending {
    fn scored(self, answers: Answers) -> Scoring {
        match answers.judge(self.stop.said(), &self.run.scratch) {
            Some(judge) => Scoring::Judging(Boxed::new(Judging { judge, answers, pending: self })),
            None => self.judged(answers, &BTreeSet::new(), Unread::of::<Tree>(&[])),
        }
    }

    fn judged(self, answers: Answers, bearing: &BTreeSet<Uuid>, judging: Unread) -> Scoring {
        let Pending { stop, unread, mut run } = self;
        let arm = run.open.map_or(Recall::SEARCH, |open| open.arm);
        run.showings.push(Showing::new(arm, &stop, answers.quotes(), bearing));
        let scored = Scored::of(&stop, &run.history, answers).and(unread).and(judging).judged(bearing);
        run.scored(scored).turned()
    }
}

#[steps]
impl Pending {
    #[asks(judge: Prompt)]
    pub fn judging(answers: Answers, pending: Pending, judge: Result<Reply, Unanswered<Unreplied>>) -> Scoring {
        let bearing = judge.ignoring(Ignored::Unreplied).and_then(|reply| answers.bearing(&reply));
        let unread = Unread::of(&[bearing.as_ref()]);
        pending.judged(answers, &bearing.unwrap_or_default(), unread)
    }
}
