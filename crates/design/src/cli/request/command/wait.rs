use std::time::Duration;

use console_ports::Shown;
use file_ports::{Location, Size};
use invariants::Ignoring;
use json_derive::Ours;
use machine::{Answered, Asked, Edge, Ended, Refusal, Request, Say, State, Tail, Tailed};
use machine_derive::{Asking, Next};
use newtype::Newtype;
use newtype_derive::{Newtype, Serialize};
use timer_ports::{Deadline, Due, Elapsed, Pause, Timeout, Wall};

use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Encoded, Ground};
use crate::cli::uttered::Uttered;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Waiting {
    Until(Wall),
    For(Timeout),
    Growing(Growing),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Growing {
    span: Timeout,
    log: Location,
}

#[derive(Clone, Copy, Debug, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Watching {
    progress: Timeout,
}

#[derive(Clone, Debug)]
pub struct Watcher {
    progress: Timeout,
    log: Option<Location>,
}

#[derive(Clone, Debug)]
struct Watch {
    watcher: Watcher,
    deadline: Deadline,
    told: Wall,
    start: Wall,
}

#[derive(Debug)]
pub struct Starting {
    waiting: Waiting,
    watcher: Watcher,
}

#[derive(Next, Debug)]
pub enum Watched {
    Passed(Ended<Result<Uttered, Failure>>),
    Telling(Telling),
    Pausing(Pausing),
}

#[derive(Newtype, Serialize, Clone, Copy, Debug)]
struct Seconds(u64);

#[derive(Ours, serde::Serialize, Clone, Copy, Debug)]
struct Left {
    left: Seconds,
}

#[derive(Ours, serde::Serialize, Clone, Copy, Debug)]
struct Waited {
    waited: Seconds,
}

impl Growing {
    #[must_use]
    pub fn new(span: Timeout, log: Location) -> Growing {
        Growing { span, log }
    }
}

impl Edge<&Ground> for Waiting {
    type Next = Starting;

    fn take(self, ground: &Ground) -> Starting {
        let watcher = match &self {
            Waiting::Until(_) | Waiting::For(_) => ground.watcher(None),
            Waiting::Growing(Growing { log, .. }) => ground.watcher(Some(log)),
        };
        Starting { waiting: self, watcher }
    }
}

impl Request for Starting {
    type Answer = Wall;

    fn asked(&self, _: Wall) -> Vec<Asked> {
        Vec::new()
    }

    fn heard(&self, _: &[Answered], now: Wall) -> Wall {
        now
    }
}

impl State for Starting {
    type Next = Watched;

    fn next(self, start: Wall) -> Watched {
        let Starting { waiting, watcher } = self;
        let deadline = match waiting {
            Waiting::Until(wall) => Deadline::from(wall),
            Waiting::For(span) | Waiting::Growing(Growing { span, .. }) => Deadline::after(start, span),
        };
        Watch { watcher, deadline, told: start, start }.watched(start)
    }
}

#[derive(Asking, Debug)]
pub struct Telling {
    #[asks]
    said: Say,
    pause: Pause,
    tails: Vec<Tail>,
    watch: Watch,
}

#[derive(Asking, Debug)]
pub struct Pausing {
    #[asks]
    pause: Pause,
    #[asks]
    tails: Vec<Tail>,
    watch: Watch,
}

impl Watching {
    pub fn over(self, log: Option<Location>) -> Watcher {
        Watcher { progress: self.progress, log }
    }
}

impl Watcher {
    fn tails(&self) -> Vec<Tail> {
        self.log.iter().map(|log| Tail::new(log.clone(), Size::new(0), self.progress)).collect()
    }

    fn told(&self, now: Wall) -> Wall {
        now.after(Elapsed::from(self.progress))
    }

    fn stalled(&self, read: Vec<Result<Tailed, Refusal>>) -> Option<Failure> {
        let due = |heard: Result<Tailed, Refusal>| match heard {
            Ok(tailed) => tailed.due(self.progress),
            Err(_unread) => Due::Passed,
        };
        let quiet = read.into_iter().any(|heard| due(heard) == Due::Passed);
        self.log.clone().filter(|_log| quiet).map(Failure::Stalled)
    }
}

impl Watch {
    const SLICE: u32 = 60;

    fn watched(self, now: Wall) -> Watched {
        match self.deadline.due(now) {
            Due::Passed => {
                let waited = Waited { waited: Seconds::of(now.since(self.start)) };
                let said = Shown::said(format!("{}\n", Encoded::lines([&waited]).read()));
                Watched::Passed(Ended::new(Ok(Uttered::new(said, Ok(Outcome::Waited)))))
            }
            Due::Pending => {
                let left = self.deadline.left(now);
                let seconds = Duration::from(left).as_secs().clamp(1, u64::from(Self::SLICE));
                let pause = Pause::new(u32::try_from(seconds).ignoring(Ignored::Unsliced).unwrap_or(Self::SLICE));
                let tails = self.watcher.tails();
                match Deadline::from(self.told).due(now) {
                    Due::Passed => {
                        let said = Say::new(Encoded::lines([&Left { left: Seconds::of(left) }]));
                        Watched::Telling(Telling { said, pause, tails, watch: self })
                    }
                    Due::Pending => Watched::Pausing(Pausing { pause, tails, watch: self }),
                }
            }
        }
    }
}

impl State for Telling {
    type Next = Pausing;

    fn next(self, now: Self::Answer) -> Pausing {
        let Telling { pause, tails, watch, .. } = self;
        let told = Watch { told: watch.watcher.told(now), ..watch };
        Pausing { pause, tails, watch: told }
    }
}

impl State for Pausing {
    type Next = Watched;

    fn next(self, PausingAsks { pause: now, tails: read }: Self::Answer) -> Watched {
        let watch = self.watch;
        match watch.watcher.stalled(read) {
            Some(failure) => Watched::Passed(Ended::new(Err(failure))),
            None => watch.watched(now),
        }
    }
}

impl Seconds {
    fn of(span: Elapsed) -> Seconds {
        Seconds(Duration::from(span).as_secs())
    }
}
