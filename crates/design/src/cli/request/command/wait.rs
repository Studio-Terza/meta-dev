use file_ports::{Joint, Size};
use json_derive::Ours;
use machine::{Answerer, Driven, Ended, Played, Refusal, Say, Tail, Tailed, Tape};
use machine_derive::{Driven, State};
use number_ports::Count;
use timer_ports::{Deadline, Due, Elapsed, Pause, Timeout, Unit, Wall};
use toml_derive::Configured;
use toml_ports::Configured;

use crate::Outcome;
use crate::cli::failure::Failure;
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

#[derive(Configured, serde::Deserialize, Clone, Copy, Debug)]
#[configured("wait.toml")]
struct Pace {
    slice: Timeout,
    progress: Timeout,
}

#[derive(Clone, Debug)]
struct Watch {
    pace: Pace,
    deadline: Deadline,
    told: Wall,
    start: Wall,
    log: Option<Place>,
}

#[derive(Driven, Debug)]
enum Watched {
    Passed(Ended<Result<Uttered, Failure>>),
    Telling(Telling),
    Pausing(Pausing),
}

#[derive(Ours, serde::Serialize, Clone, Copy, Debug)]
struct Left {
    left: Count,
}

#[derive(Ours, serde::Serialize, Clone, Copy, Debug)]
struct Waited {
    waited: Count,
}

impl Growing {
    #[must_use]
    pub fn new(span: Timeout, log: Given) -> Growing {
        Growing { span, log }
    }
}

impl Waiting {
    pub fn waited<A: Answerer>(self, ground: &Ground, tape: Tape<A>) -> Played<Result<Uttered, Failure>> {
        let start = tape.made(|now| now);
        match Pace::configured() {
            Ok(pace) => {
                let (deadline, log) = match self {
                    Waiting::Until(wall) => (Deadline::new(wall), None),
                    Waiting::For(span) => (Deadline::after(start, span), None),
                    Waiting::Growing(Growing { span, log }) => {
                        (Deadline::after(start, span), Some(ground.resolved(&log)))
                    }
                };
                Watch { pace, deadline, told: start, start, log }.watched(start).driven(tape)
            }
            Err(unread) => Ended(Err(Failure::Unconfigured(unread))).driven(tape),
        }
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
    fn watched(self, now: Wall) -> Watched {
        match self.deadline.due(now) {
            Due::Passed => {
                let waited = Waited { waited: now.since(self.start).whole(Unit::Seconds) };
                let said = Encoded::of(&waited).shown(Joint::Lines);
                Watched::Passed(Ended(Ok(Uttered::new(said, Ok(Outcome::Waited)))))
            }
            Due::Pending => {
                let left = self.deadline.left(now);
                let pause = Pause::within(left, self.pace.slice);
                let tails = self.log.iter().map(|log| Tail(log.file(), Size::default(), self.pace.progress)).collect();
                match Deadline::new(self.told).due(now) {
                    Due::Passed => {
                        let said = Say(Encoded::of(&Left { left: left.whole(Unit::Seconds) }).shown(Joint::Rows));
                        Watched::Telling(Telling { said, pause, tails, watch: self })
                    }
                    Due::Pending => Watched::Pausing(Pausing { pause, tails, watch: self }),
                }
            }
        }
    }

    fn telling(Telling { pause, tails, watch, .. }: Telling, now: Wall) -> Pausing {
        let told = Watch { told: now.after(Elapsed::from(watch.pace.progress)), ..watch };
        Pausing { pause, tails, watch: told }
    }

    fn pausing(Pausing { watch, .. }: Pausing, now: Wall, read: Vec<Result<Tailed, Refusal>>) -> Watched {
        let silent = |heard: Result<Tailed, Refusal>| {
            let touched = heard.map(|tailed| Due::within(tailed.aged.touched, watch.pace.progress));
            matches!(touched, Ok(Due::Passed) | Err(_))
        };
        let stalled = read.into_iter().any(silent).then(|| watch.log.clone()).flatten();
        match stalled {
            Some(log) => Watched::Passed(Ended(Err(Failure::Stalled(log.at(|at| at))))),
            None => watch.watched(now),
        }
    }
}
