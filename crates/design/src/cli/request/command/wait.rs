use std::time::Duration;

use console_ports::Shown;
use file_ports::{Size, Stamp};
use invariants::Ignoring;
use json_derive::Ours;
use machine::{Answerer, Driven, Ended, Played, Refusal, Say, Tail, Tailed, Tape};
use machine_derive::{Next, State};
use newtype::Wrapping;
use newtype_derive::{Newtype, Serialize};
use timer_ports::{Deadline, Due, Elapsed, Pause, Timeout, Wall};

use crate::Outcome;
use crate::cli::failure::Failure;
use crate::cli::request::ignored::Ignored;
use crate::cli::request::{Encoded, Given, Ground, Place};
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
    log: Given,
}

#[derive(Clone, Debug)]
struct Watch {
    deadline: Deadline,
    told: Wall,
    start: Wall,
    log: Option<Place>,
}

#[derive(Next, Debug)]
enum Watched {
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
    pub fn new(span: Timeout, log: Given) -> Growing {
        Growing { span, log }
    }
}

impl Waiting {
    pub fn waited<A: Answerer>(self, ground: &Ground, tape: Tape<A>) -> Played<Result<Uttered, Failure>> {
        let start = tape.now();
        let watch = match self {
            Waiting::Until(wall) => Watch { deadline: Deadline::new(wall), told: start, start, log: None },
            Waiting::For(span) => Watch { deadline: Deadline::after(start, span), told: start, start, log: None },
            Waiting::Growing(Growing { span, log }) => {
                let watched = ground.resolved(&log);
                Watch { deadline: Deadline::after(start, span), told: start, start, log: Some(watched) }
            }
        };
        watch.watched(start).driven(tape)
    }
}

#[derive(State, Debug)]
#[state(Next = Pausing, by = Watch::telling)]
struct Telling {
    #[asks]
    said: Say,
    pause: Pause,
    tails: Vec<Tail>,
    watch: Watch,
}

#[derive(State, Debug)]
#[state(Next = Watched, by = Watch::pausing)]
struct Pausing {
    #[asks]
    pause: Pause,
    #[asks]
    tails: Vec<Tail>,
    watch: Watch,
}

impl Watch {
    const SLICE: u32 = 60;
    const PROGRESS: Timeout = Timeout::new(20 * 60);

    fn watched(self, now: Wall) -> Watched {
        match self.deadline.due(now) {
            Due::Passed => {
                let waited = Waited { waited: Seconds::of(now.since(self.start)) };
                let said = Shown::said(format!("{}\n", Encoded::lines([&waited]).read()));
                Watched::Passed(Ended(Ok(Uttered::new(said, Ok(Outcome::Waited)))))
            }
            Due::Pending => {
                let left = self.deadline.inner().since(now);
                let seconds = Duration::from(left).as_secs().clamp(1, u64::from(Self::SLICE));
                let pause = Pause::new(u32::try_from(seconds).ignoring(Ignored::Unsliced).unwrap_or(Self::SLICE));
                let tails = self.log.iter().map(|log| Tail(log.file(), Size::new(0), Watch::PROGRESS)).collect();
                match Deadline::new(self.told).due(now) {
                    Due::Passed => {
                        let said = Say(Encoded::lines([&Left { left: Seconds::of(left) }]));
                        Watched::Telling(Telling { said, pause, tails, watch: self })
                    }
                    Due::Pending => Watched::Pausing(Pausing { pause, tails, watch: self }),
                }
            }
        }
    }

    fn telling(Telling { pause, tails, watch, .. }: Telling, now: Wall) -> Pausing {
        let told = Watch { told: now.after(Elapsed::from(Watch::PROGRESS)), ..watch };
        Pausing { pause, tails, watch: told }
    }

    fn pausing(Pausing { watch, .. }: Pausing, now: Wall, read: Vec<Result<Tailed, Refusal>>) -> Watched {
        let quiet = Duration::from(Elapsed::from(Watch::PROGRESS));
        let silent = |heard: Result<Tailed, Refusal>| match heard {
            Ok(tailed) => Duration::from(tailed.aged.since(Stamp::Touched)) >= quiet,
            Err(_gone) => true,
        };
        let stalled = read.into_iter().any(silent).then(|| watch.log.clone()).flatten();
        match stalled {
            Some(log) => Watched::Passed(Ended(Err(Failure::Stalled(log.inner().clone())))),
            None => watch.watched(now),
        }
    }
}

impl Seconds {
    fn of(span: Elapsed) -> Seconds {
        Seconds(Duration::from(span).as_secs())
    }
}
