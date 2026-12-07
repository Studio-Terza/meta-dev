mod boundary;
mod slice;

use console_ports::Shown;
use design_messages::{OwnerHistory, Said};
use file_ports::{Location, Text};
use json_ports::Json;
use machine::{Boxed, Edge, Ended, Fetch, Make, Next, Read, Refusal, Write, Written, steps};
use toml_ports::Toml;
use transcript_ports::Instant;

use super::super::{Given, Ground, Kept, Place};
use claude_ports::{Prompt, Reply, Unreplied};
use dispatch_ports::Unanswered;
use invariants::Ignoring;
use newtype::Wrapping;

use super::hook::answers::{Answers, Moment, Unread};
use super::hook::tree::{
    Building, Consolidated, Consolidating, Consolidator, Grove, Looked, Looking, Planted, Round, Tree,
};
use crate::Outcome;
use crate::cli::Count;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::uttered::Uttered;
use boundary::{Record, Scored, Verdict};
pub use slice::Slice;
use slice::{Log, Stop, Window};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Recall {
    Measured { slice: Slice, arm: Arm },
    Checked,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arm {
    Incumbent,
    Consolidated,
}

#[derive(Debug)]
pub struct Sliced {
    slice: Slice,
    window: Window,
    arm: Arm,
}

#[derive(Next, Debug)]
pub enum Scoring {
    Planting(Boxed<Building<Rooting>>),
    Rooted(Rooted),
    Seeing(Seeing),
    Tending(Boxed<Consolidating<Tended>>),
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
    arm: Arm,
}

#[derive(Edge, Debug)]
#[edge(on = Consolidated, to = Scoring, by = Tended::tended)]
pub struct Tended {
    pending: Pending,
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
    tended: Unread,
}

impl Recall {
    const RECORD: &'static str = "crates/design/recall.toml";

    pub fn begun(self, ground: &Ground) -> Result<Recalling, Failure> {
        match self {
            Recall::Measured { slice, arm } => {
                let logs = slice.sessions()?.iter().map(|session| Read(ground.transcript(session).file())).collect();
                let place = ground.kept(Kept::Agents);
                let sapling = match arm {
                    Arm::Incumbent => Kept::Sapling,
                    Arm::Consolidated => Kept::Grafted,
                };
                Ok(Recalling::Gathering(Gathering {
                    logs,
                    owners: Fetch(OwnerHistory),
                    scratch: Make(place.file()),
                    place,
                    file: ground.kept(sapling),
                    sliced: Sliced { slice, window: slice.window()?, arm },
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
    #[asks(logs: Vec<Read>, owners: Fetch<OwnerHistory>, scratch: Make)]
    pub fn gathering(
        place: &Place,
        file: Place,
        sliced: Sliced,
        logs: Vec<Result<Text, Refusal>>,
        owners: Result<Vec<Said>, Refusal>,
        made: Result<Written, Refusal>,
    ) -> Scoring {
        let read: Result<Vec<Text>, Refusal> = logs.into_iter().collect();
        match (read, owners, made) {
            (Ok(texts), Ok(history), Ok(_made)) => {
                let Sliced { slice, window, arm } = sliced;
                let mut rest: Vec<Stop> = slice.held_out(texts.iter().map(Log::read).collect(), &window);
                rest.reverse();
                let before = |said: &&Said| AsRef::<Instant>::as_ref(*said) < &window.after;
                let rooted: Vec<Said> = history.iter().filter(before).cloned().collect();
                let run = Run { rest, history, scored: Vec::new(), scratch: place.clone(), file, arm };
                Scoring::Planting(Boxed::new(Grove::planted(&rooted, place, Rooting { run })))
            }
            (Err(refused), _, _) | (_, Err(refused), _) | (_, _, Err(refused)) => {
                Scoring::Ended(Ended(Err(Failure::Refused(refused))))
            }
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

impl Tended {
    fn tended(self, consolidated: Consolidated) -> Scoring {
        let Consolidated { tree, unread, .. } = consolidated;
        Pending { tended: unread, ..self.pending }.looking(Some(tree))
    }
}

impl Rooting {
    fn rooted(self, planted: Planted) -> Scoring {
        let unread = planted.unread().total();
        let file = self.run.file.clone();
        match (unread.into_inner(), Json::Compact.written(&planted.tree())) {
            (0, Ok(json)) => Scoring::Rooted(Rooted { write: Write(file.file(), Text::new(json)), run: self.run }),
            (0, Err(unrendered)) => Scoring::Ended(Ended(Err(Failure::Unplanted(unrendered)))),
            (_failed, _json) => Scoring::Ended(Ended(Err(Failure::Unbuilt))),
        }
    }
}

#[steps]
impl Run {
    #[asks(write: Write)]
    pub fn rooted(run: Run, written: Result<Written, Refusal>) -> Scoring {
        match written {
            Ok(_written) => run.next(),
            Err(refused) => Scoring::Ended(Ended(Err(Failure::Refused(refused)))),
        }
    }

    fn next(mut self) -> Scoring {
        if let Some(stop) = self.rest.pop() {
            let tree = Read(self.file.file());
            Scoring::Seeing(Seeing { tree, pending: Pending { stop, run: self, tended: Unread::none() } })
        } else {
            let record = Record::of(&self.scored);
            let written = Toml::written(&record).map_err(Failure::Unwritten);
            Scoring::Ended(Ended(written.map(|text| Uttered::new(Shown::said(text), Ok(Outcome::Recalled)))))
        }
    }
}

#[steps]
impl Pending {
    #[asks(tree: Read)]
    pub fn seeing(pending: Pending, planted: Result<Text, Refusal>) -> Scoring {
        match (pending.run.arm, Tree::read(planted)) {
            (Arm::Consolidated, Some(tree)) => {
                let round = Round {
                    history: pending.stop.before(&pending.run.history),
                    done: Vec::new(),
                    scratch: pending.run.scratch.clone(),
                    file: pending.run.file.clone(),
                };
                Scoring::Tending(Boxed::new(Consolidator::begun(tree, round, Tended { pending })))
            }
            (Arm::Incumbent | Arm::Consolidated, read) => pending.looking(read),
        }
    }

    fn looking(self, tree: Option<Tree>) -> Scoring {
        let among = self.stop.before(&self.run.history);
        let said = self.stop.said().clone();
        let (scratch, file) = (self.run.scratch.clone(), self.run.file.clone());
        let looking =
            Looking { scratch: &scratch, said: &said, moment: Moment::Stopping, history: &among, file: &file };
        Scoring::Looking(Boxed::new(Grove::looked(looking, tree, self)))
    }

    fn scored(self, answers: Answers) -> Scoring {
        match answers.judge(self.stop.said(), &self.run.scratch) {
            Some(judge) => Scoring::Judging(Judging { judge, answers, pending: self }),
            None => self.judged(answers, Count::new(0), Unread::none()),
        }
    }

    fn judged(self, answers: Answers, bearing: Count, judging: Unread) -> Scoring {
        let Pending { stop, mut run, tended } = self;
        run.scored.push(Scored::of(&stop, &run.history, answers, bearing, judging.plus(tended)));
        run.next()
    }

    #[asks(judge: Prompt)]
    pub fn judging(answers: Answers, pending: Pending, judge: Result<Reply, Unanswered<Unreplied>>) -> Scoring {
        let bearing = judge.as_ref().ignoring(Ignored::Unreplied).and_then(|reply| answers.bearing(reply));
        let unread = Unread::none().counted(judge, bearing.as_ref());
        pending.judged(answers, bearing.unwrap_or(Count::new(0)), unread)
    }
}
